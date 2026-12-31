package com.norythm.passwd.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.norythm.passwd.R
import com.norythm.passwd.VaultRepository
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileAuditReport
import uniffi.masterpasswd_mobile.MobileBreachedEntry

@Composable
fun AuditScreen(onToast: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var report by remember { mutableStateOf<MobileAuditReport?>(null) }
    var breaches by remember { mutableStateOf<List<MobileBreachedEntry>?>(null) }
    var checkingHibp by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        runCatching { VaultRepository.runLocalAudit() }
            .onSuccess { report = it }
            .onFailure { onToast(it.message ?: "Audit failed") }
    }

    val r = report ?: return

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom,
        ) {
            Column {
                Text(
                    text = stringResource(R.string.security_score),
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(
                    text = "${r.score} / 100",
                    style = MaterialTheme.typography.headlineMedium,
                    fontWeight = FontWeight.Bold,
                    color = when {
                        r.score.toInt() >= 80 -> MaterialTheme.colorScheme.secondary
                        r.score.toInt() >= 50 -> MaterialTheme.colorScheme.primary
                        else -> MaterialTheme.colorScheme.error
                    },
                )
            }
            Text(
                text = "${r.totalEntries}",
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }

        LinearProgressIndicator(
            progress = { (r.score.toFloat() / 100f).coerceIn(0f, 1f) },
            modifier = Modifier
                .fillMaxWidth()
                .height(6.dp),
        )

        Button(
            onClick = {
                checkingHibp = true
                scope.launch {
                    runCatching { VaultRepository.runHibpAudit() }
                        .onSuccess { breaches = it }
                        .onFailure { onToast(it.message ?: "HIBP check failed") }
                    checkingHibp = false
                }
            },
            enabled = !checkingHibp,
            modifier = Modifier.fillMaxWidth(),
        ) {
            if (checkingHibp) {
                CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
            } else {
                Text(stringResource(R.string.run_hibp))
            }
        }

        breaches?.let { list ->
            HorizontalDivider(color = MaterialTheme.colorScheme.outline)
            AuditSection(
                title = "${stringResource(R.string.breached)} (${list.size})",
                items = list.map { "${it.platform} (${it.breachCount})" },
                emptyText = stringResource(R.string.clean),
            )
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
        AuditSection(
            title = "${stringResource(R.string.weak)} (${r.weakEntries.size})",
            items = r.weakEntries.map { "${it.platform} · ${it.tier}" },
            emptyText = stringResource(R.string.clean),
        )

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
        AuditSection(
            title = "${stringResource(R.string.reused)} (${r.reusedGroups.size})",
            items = r.reusedGroups.map { it.joinToString(", ") },
            emptyText = stringResource(R.string.clean),
        )

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
        AuditSection(
            title = "${stringResource(R.string.stale)} (${r.staleEntries.size})",
            items = r.staleEntries.map { "${it.platform} (${it.ageDays}d)" },
            emptyText = stringResource(R.string.clean),
        )

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
        AuditSection(
            title = "${stringResource(R.string.no_2fa_label)} (${r.missingTotp.size})",
            items = r.missingTotp,
            emptyText = stringResource(R.string.clean),
        )
    }
}

@Composable
private fun AuditSection(
    title: String,
    items: List<String>,
    emptyText: String,
) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
        )
        if (items.isEmpty()) {
            Text(
                text = emptyText,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.secondary,
            )
        } else {
            items.forEach { line ->
                Text(
                    text = line,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}
