package com.norythm.passwd.autofill

import android.app.PendingIntent
import android.app.assist.AssistStructure
import android.content.Context
import android.content.Intent
import android.os.CancellationSignal
import android.service.autofill.AutofillService
import android.service.autofill.Dataset
import android.service.autofill.FillCallback
import android.service.autofill.FillRequest
import android.service.autofill.FillResponse
import android.service.autofill.SaveCallback
import android.service.autofill.SaveRequest
import android.text.InputType
import android.view.View
import android.view.autofill.AutofillId
import android.view.autofill.AutofillValue
import android.widget.RemoteViews
import com.norythm.passwd.R
import com.norythm.passwd.VaultRepository
import uniffi.masterpasswd_mobile.MobileAutofillMatch

data class ParsedAutofillFields(
    val webDomain: String?,
    val androidPackage: String?,
    val usernameIds: List<AutofillId>,
    val passwordIds: List<AutofillId>,
    val otpIds: List<AutofillId>,
) {
    val allFieldIds: List<AutofillId>
        get() = (usernameIds + passwordIds + otpIds).distinct()
}

class NorythmAutofillService : AutofillService() {

    override fun onFillRequest(
        request: FillRequest,
        cancellationSignal: CancellationSignal,
        callback: FillCallback,
    ) {
        val structure = request.fillContexts.lastOrNull()?.structure ?: run {
            callback.onSuccess(null)
            return
        }
        val parsed = parseAssistStructure(structure)
        if (parsed.allFieldIds.isEmpty()) {
            callback.onSuccess(null)
            return
        }

        // If vault is locked, return an authenticated FillResponse launching AutofillAuthActivity
        if (!VaultRepository.isVaultUnlockedSync()) {
            val authIntent = Intent(this, AutofillAuthActivity::class.java).apply {
                putExtra(AutofillAuthActivity.EXTRA_MODE, AutofillAuthActivity.MODE_UNLOCK)
                putExtra(AutofillAuthActivity.EXTRA_WEB_DOMAIN, parsed.webDomain)
                putExtra(AutofillAuthActivity.EXTRA_PACKAGE, parsed.androidPackage)
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_USERNAME_IDS,
                    ArrayList(parsed.usernameIds),
                )
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_PASSWORD_IDS,
                    ArrayList(parsed.passwordIds),
                )
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_OTP_IDS,
                    ArrayList(parsed.otpIds),
                )
            }
            val pi = PendingIntent.getActivity(
                this,
                request.id,
                authIntent,
                PendingIntent.FLAG_CANCEL_CURRENT or PendingIntent.FLAG_MUTABLE,
            )
            val presentation = makePresentation(
                this,
                getString(R.string.autofill_unlock_title),
                parsed.webDomain ?: parsed.androidPackage ?: getString(R.string.app_name),
            )
            val response = FillResponse.Builder()
                .setAuthentication(parsed.allFieldIds.toTypedArray(), pi.intentSender, presentation)
                .build()
            callback.onSuccess(response)
            return
        }

        val response = buildUnlockedFillResponse(this, request.id, parsed)
        callback.onSuccess(response)
    }

    override fun onSaveRequest(request: SaveRequest, callback: SaveCallback) {
        // Vault edits are explicitly confirmed inside NorythmPasswd to avoid accidental overwrites
        callback.onSuccess()
    }

    companion object {
        fun parseAssistStructure(structure: AssistStructure): ParsedAutofillFields {
            var webDomain: String? = null
            val androidPackage: String? = structure.activityComponent?.packageName
            val usernameIds = mutableListOf<AutofillId>()
            val passwordIds = mutableListOf<AutofillId>()
            val otpIds = mutableListOf<AutofillId>()

            fun traverse(node: AssistStructure.ViewNode) {
                if (webDomain.isNullOrBlank() && !node.webDomain.isNullOrBlank()) {
                    webDomain = node.webDomain
                }

                val autofillId = node.autofillId
                if (autofillId != null && node.autofillType != View.AUTOFILL_TYPE_NONE) {
                    val hints = node.autofillHints?.map { it.lowercase() }.orEmpty()
                    val idEntry = node.idEntry?.lowercase().orEmpty()
                    val hintText = node.hint?.lowercase().orEmpty()
                    val htmlName = node.htmlInfo?.attributes
                        ?.firstOrNull { it.first.equals("name", ignoreCase = true) || it.first.equals("autocomplete", ignoreCase = true) }
                        ?.second?.lowercase().orEmpty()
                    val combined = "$idEntry $hintText $htmlName ${hints.joinToString(" ")}"

                    val inputType = node.inputType
                    val variation = inputType and InputType.TYPE_MASK_VARIATION
                    val isPasswordInput = variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                        variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
                        variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD ||
                        variation == InputType.TYPE_NUMBER_VARIATION_PASSWORD

                    val isOtp = combined.contains("otp") ||
                        combined.contains("totp") ||
                        combined.contains("2fa") ||
                        combined.contains("one-time-code") ||
                        combined.contains("verification") ||
                        combined.contains("backup") ||
                        combined.contains("recovery") ||
                        combined.contains("auth_code")

                    val isPassword = isPasswordInput ||
                        hints.any { it.contains("password") } ||
                        combined.contains("passwd") ||
                        combined.contains("password")

                    val isUsername = hints.any {
                        it.contains("username") || it.contains("email")
                    } || combined.contains("email") ||
                        combined.contains("username") ||
                        combined.contains("login") ||
                        combined.contains("user")

                    when {
                        isOtp -> otpIds.add(autofillId)
                        isPassword -> passwordIds.add(autofillId)
                        isUsername -> usernameIds.add(autofillId)
                    }
                }

                for (i in 0 until node.childCount) {
                    traverse(node.getChildAt(i))
                }
            }

            for (i in 0 until structure.windowNodeCount) {
                traverse(structure.getWindowNodeAt(i).rootViewNode)
            }

            return ParsedAutofillFields(
                webDomain = webDomain,
                androidPackage = androidPackage,
                usernameIds = usernameIds.distinct(),
                passwordIds = passwordIds.distinct(),
                otpIds = otpIds.distinct(),
            )
        }

        fun buildUnlockedFillResponse(
            context: Context,
            requestId: Int,
            parsed: ParsedAutofillFields,
        ): FillResponse {
            val matches = VaultRepository.autofillMatchesSync(parsed.webDomain, parsed.androidPackage)
            val builder = FillResponse.Builder()

            for ((idx, match) in matches.take(6).withIndex()) {
                // 1. Login Dataset (username/email + password)
                if (parsed.usernameIds.isNotEmpty() || parsed.passwordIds.isNotEmpty()) {
                    builder.addDataset(buildLoginDataset(context, parsed, match))
                }

                // 2. Live 6-digit TOTP Dataset (for OTP fields or passwordless 2FA screens)
                val totp = match.totpCode
                if (!totp.isNullOrBlank() && parsed.otpIds.isNotEmpty()) {
                    val remaining = match.totpRemainingSecs ?: 30uL
                    val pres = makePresentation(
                        context,
                        context.getString(R.string.autofill_totp_code, match.platform, remaining.toLong()),
                        totp,
                    )
                    val ds = Dataset.Builder()
                    for (otpId in parsed.otpIds) {
                        ds.setValue(otpId, AutofillValue.forText(totp), pres)
                    }
                    builder.addDataset(ds.build())
                }

                // 3. "Use Backup Code" Dataset (authenticated so code is consumed only when tapped!)
                if (match.backupCodesCount > 0u && parsed.otpIds.isNotEmpty()) {
                    val useIntent = Intent(context, AutofillAuthActivity::class.java).apply {
                        putExtra(AutofillAuthActivity.EXTRA_MODE, AutofillAuthActivity.MODE_USE_BACKUP_CODE)
                        putExtra(AutofillAuthActivity.EXTRA_PLATFORM, match.platform)
                        putParcelableArrayListExtra(
                            AutofillAuthActivity.EXTRA_OTP_IDS,
                            ArrayList(parsed.otpIds),
                        )
                    }
                    val pi = PendingIntent.getActivity(
                        context,
                        requestId * 100 + idx + 1,
                        useIntent,
                        PendingIntent.FLAG_CANCEL_CURRENT or PendingIntent.FLAG_MUTABLE,
                    )
                    val pres = makePresentation(
                        context,
                        context.getString(R.string.autofill_use_backup_code, match.platform),
                        "${match.backupCodesCount} codes left",
                    )
                    val ds = Dataset.Builder()
                        .setAuthentication(pi.intentSender)
                    for (otpId in parsed.otpIds) {
                        ds.setValue(otpId, null, pres)
                    }
                    builder.addDataset(ds.build())
                }
            }

            // 4. "Search NorythmPasswd..." manual fallback dataset
            val searchIntent = Intent(context, AutofillAuthActivity::class.java).apply {
                putExtra(AutofillAuthActivity.EXTRA_MODE, AutofillAuthActivity.MODE_SEARCH)
                putExtra(AutofillAuthActivity.EXTRA_WEB_DOMAIN, parsed.webDomain)
                putExtra(AutofillAuthActivity.EXTRA_PACKAGE, parsed.androidPackage)
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_USERNAME_IDS,
                    ArrayList(parsed.usernameIds),
                )
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_PASSWORD_IDS,
                    ArrayList(parsed.passwordIds),
                )
                putParcelableArrayListExtra(
                    AutofillAuthActivity.EXTRA_OTP_IDS,
                    ArrayList(parsed.otpIds),
                )
            }
            val searchPi = PendingIntent.getActivity(
                context,
                requestId * 100 + 99,
                searchIntent,
                PendingIntent.FLAG_CANCEL_CURRENT or PendingIntent.FLAG_MUTABLE,
            )
            val searchPres = makePresentation(
                context,
                context.getString(R.string.autofill_search_more),
                context.getString(R.string.app_name),
            )
            val searchDs = Dataset.Builder().setAuthentication(searchPi.intentSender)
            for (fid in parsed.allFieldIds) {
                searchDs.setValue(fid, null, searchPres)
            }
            builder.addDataset(searchDs.build())

            return builder.build()
        }

        fun buildLoginDataset(
            context: Context,
            parsed: ParsedAutofillFields,
            match: MobileAutofillMatch,
        ): Dataset {
            val subtitle = buildString {
                append(match.email.ifBlank { match.platform })
                if (!match.totpCode.isNullOrBlank()) {
                    append(" · 2FA ")
                    append(match.totpCode)
                }
            }
            val presentation = makePresentation(context, match.platform, subtitle)
            val ds = Dataset.Builder()
            for (uId in parsed.usernameIds) {
                ds.setValue(uId, AutofillValue.forText(match.email), presentation)
            }
            for (pId in parsed.passwordIds) {
                ds.setValue(pId, AutofillValue.forText(match.password), presentation)
            }
            if (parsed.usernameIds.isEmpty() && parsed.passwordIds.isEmpty() && !match.totpCode.isNullOrBlank()) {
                for (oId in parsed.otpIds) {
                    ds.setValue(oId, AutofillValue.forText(match.totpCode), presentation)
                }
            }
            return ds.build()
        }

        fun makePresentation(context: Context, title: String, subtitle: String): RemoteViews =
            RemoteViews(context.packageName, android.R.layout.simple_list_item_2).apply {
                setTextViewText(android.R.id.text1, title)
                setTextViewText(android.R.id.text2, subtitle)
            }
    }
}
