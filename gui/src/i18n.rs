use iced::alignment::Horizontal;
use iced::widget::{text, text_input};
use iced::{Alignment, Length};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    #[default]
    En,
    Ar,
}

impl Lang {
    pub fn is_rtl(self) -> bool {
        matches!(self, Self::Ar)
    }

    pub fn text_align(self) -> Horizontal {
        if self.is_rtl() {
            Horizontal::Right
        } else {
            Horizontal::Left
        }
    }

    pub fn col_align(self) -> Alignment {
        if self.is_rtl() {
            Alignment::End
        } else {
            Alignment::Start
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    AppName,
    // Nav tabs
    TabLogins,
    TabTotp,
    TabAudit,
    TabBackups,
    TabWallets,
    TabSafe,
    TabSettings,
    LockVault,
    AutoLockPrefix,
    Never,
    // Unlock / Create
    OpenVault,
    NewVault,
    VaultPath,
    Browse,
    MasterPassword,
    ConfirmPassword,
    Unlock,
    CreateVault,
    Unlocking,
    Creating,
    ErrEmptyPath,
    ErrEmptyPassword,
    ErrPasswordMismatch,
    ErrInvalidPassword,
    ErrVaultAlreadyExists,
    ErrAutoLocked,
    // Logins & Editor
    SearchPlaceholder,
    AllSections,
    Uncategorized,
    AddLogin,
    EditLogin,
    NoMatches,
    SelectEntry,
    Edit,
    Cancel,
    Save,
    Saving,
    Copy,
    Reveal,
    Hide,
    ServiceName,
    UsernameEmail,
    Password,
    Section,
    TotpSecret,
    Phone,
    Notes,
    Favorite,
    Generate,
    LastModified,
    BackupCodes,
    AddCodes,
    PasteCodesPlaceholder,
    MarkUsed,
    NoBackupCodes,
    // TOTP
    NoTotpEntries,
    SecondsLeft,
    InvalidSecret,
    // Audit
    HealthScore,
    Refresh,
    RunHibp,
    ScanningHibp,
    Weak,
    Reused,
    Stale,
    No2fa,
    Breached,
    Clean,
    ProRequired,
    // Backups
    FullBackup,
    GranularSync,
    Exporting,
    TargetFolder,
    ExportBackupPassword,
    BackupFile,
    BackupPassword,
    OverwriteConflicts,
    RestoreBackup,
    Restoring,
    ExportedFiles,
    // Wallets
    AddWallet,
    EditWallet,
    NoWallets,
    WalletName,
    WalletType,
    TypeCreditCard,
    TypeBankAccount,
    TypeCrypto,
    AddField,
    FieldName,
    FieldValue,
    SecretField,
    FieldsCount,
    // Digital Safe
    AddFile,
    ExportFile,
    NoSafeFiles,
    FileNotesPlaceholder,
    ConfirmDelete,
    Sha256Label,
    // Settings & Pro
    Language,
    Theme,
    AutoLock,
    License,
    ProTier,
    LicensedTo,
    PlanLabel,
    ExpiresLabel,
    Lifetime,
    StatusActive,
    StatusExpired,
    StatusUnlicensed,
    StatusInvalid,
    LicenseKeyPlaceholder,
    Activate,
    Remove,
    // Change Master Password
    ChangePassword,
    CurrentPassword,
    NewPassword,
    ConfirmNewPassword,
    UpdatePassword,
    UpdatingPassword,
    ErrWeakNewPassword,
    // Toasts
    ToastVaultUnlocked,
    ToastVaultCreated,
    ToastSaved,
    ToastCopied,
    ToastCodeUsed,
    ToastLicenseActivated,
    ToastLicenseRemoved,
    ToastFileAdded,
    ToastFileExported,
    ToastFileDeleted,
    ToastPasswordChanged,
}

impl Key {
    #[cfg(test)]
    pub const ALL: &'static [Key] = &[
        Key::AppName,
        Key::TabLogins,
        Key::TabTotp,
        Key::TabAudit,
        Key::TabBackups,
        Key::TabWallets,
        Key::TabSafe,
        Key::TabSettings,
        Key::LockVault,
        Key::AutoLockPrefix,
        Key::Never,
        Key::OpenVault,
        Key::NewVault,
        Key::VaultPath,
        Key::Browse,
        Key::MasterPassword,
        Key::ConfirmPassword,
        Key::Unlock,
        Key::CreateVault,
        Key::Unlocking,
        Key::Creating,
        Key::ErrEmptyPath,
        Key::ErrEmptyPassword,
        Key::ErrPasswordMismatch,
        Key::ErrInvalidPassword,
        Key::ErrVaultAlreadyExists,
        Key::ErrAutoLocked,
        Key::SearchPlaceholder,
        Key::AllSections,
        Key::Uncategorized,
        Key::AddLogin,
        Key::EditLogin,
        Key::NoMatches,
        Key::SelectEntry,
        Key::Edit,
        Key::Cancel,
        Key::Save,
        Key::Saving,
        Key::Copy,
        Key::Reveal,
        Key::Hide,
        Key::ServiceName,
        Key::UsernameEmail,
        Key::Password,
        Key::Section,
        Key::TotpSecret,
        Key::Phone,
        Key::Notes,
        Key::Favorite,
        Key::Generate,
        Key::LastModified,
        Key::BackupCodes,
        Key::AddCodes,
        Key::PasteCodesPlaceholder,
        Key::MarkUsed,
        Key::NoBackupCodes,
        Key::NoTotpEntries,
        Key::SecondsLeft,
        Key::InvalidSecret,
        Key::HealthScore,
        Key::Refresh,
        Key::RunHibp,
        Key::ScanningHibp,
        Key::Weak,
        Key::Reused,
        Key::Stale,
        Key::No2fa,
        Key::Breached,
        Key::Clean,
        Key::ProRequired,
        Key::FullBackup,
        Key::GranularSync,
        Key::Exporting,
        Key::TargetFolder,
        Key::ExportBackupPassword,
        Key::BackupFile,
        Key::BackupPassword,
        Key::OverwriteConflicts,
        Key::RestoreBackup,
        Key::Restoring,
        Key::ExportedFiles,
        Key::AddWallet,
        Key::EditWallet,
        Key::NoWallets,
        Key::WalletName,
        Key::WalletType,
        Key::TypeCreditCard,
        Key::TypeBankAccount,
        Key::TypeCrypto,
        Key::AddField,
        Key::FieldName,
        Key::FieldValue,
        Key::SecretField,
        Key::FieldsCount,
        Key::AddFile,
        Key::ExportFile,
        Key::NoSafeFiles,
        Key::FileNotesPlaceholder,
        Key::ConfirmDelete,
        Key::Sha256Label,
        Key::Language,
        Key::Theme,
        Key::AutoLock,
        Key::License,
        Key::ProTier,
        Key::LicensedTo,
        Key::PlanLabel,
        Key::ExpiresLabel,
        Key::Lifetime,
        Key::StatusActive,
        Key::StatusExpired,
        Key::StatusUnlicensed,
        Key::StatusInvalid,
        Key::LicenseKeyPlaceholder,
        Key::Activate,
        Key::Remove,
        Key::ChangePassword,
        Key::CurrentPassword,
        Key::NewPassword,
        Key::ConfirmNewPassword,
        Key::UpdatePassword,
        Key::UpdatingPassword,
        Key::ErrWeakNewPassword,
        Key::ToastVaultUnlocked,
        Key::ToastVaultCreated,
        Key::ToastSaved,
        Key::ToastCopied,
        Key::ToastCodeUsed,
        Key::ToastLicenseActivated,
        Key::ToastLicenseRemoved,
        Key::ToastFileAdded,
        Key::ToastFileExported,
        Key::ToastFileDeleted,
        Key::ToastPasswordChanged,
    ];
}

pub fn tr(lang: Lang, key: Key) -> &'static str {
    match (lang, key) {
        (Lang::En, Key::AppName) => "NorythmPasswd",
        (Lang::Ar, Key::AppName) => "NorythmPasswd",

        (Lang::En, Key::TabLogins) => "Logins",
        (Lang::Ar, Key::TabLogins) => "الحسابات",
        (Lang::En, Key::TabTotp) => "2FA / TOTP",
        (Lang::Ar, Key::TabTotp) => "التحقق الثنائي",
        (Lang::En, Key::TabAudit) => "Audit",
        (Lang::Ar, Key::TabAudit) => "فحص الأمان",
        (Lang::En, Key::TabBackups) => "Backups",
        (Lang::Ar, Key::TabBackups) => "النسخ الاحتياطي",
        (Lang::En, Key::TabWallets) => "Wallets",
        (Lang::Ar, Key::TabWallets) => "المحافظ",
        (Lang::En, Key::TabSafe) => "Digital Safe",
        (Lang::Ar, Key::TabSafe) => "الخزنة الرقمية",
        (Lang::En, Key::TabSettings) => "Settings",
        (Lang::Ar, Key::TabSettings) => "الإعدادات",
        (Lang::En, Key::LockVault) => "Lock",
        (Lang::Ar, Key::LockVault) => "قفل الخزنة",
        (Lang::En, Key::AutoLockPrefix) => "Lock",
        (Lang::Ar, Key::AutoLockPrefix) => "قفل تلقائي",
        (Lang::En, Key::Never) => "Never",
        (Lang::Ar, Key::Never) => "أبداً",

        (Lang::En, Key::OpenVault) => "Open",
        (Lang::Ar, Key::OpenVault) => "فتح خزنة",
        (Lang::En, Key::NewVault) => "Create",
        (Lang::Ar, Key::NewVault) => "خزنة جديدة",
        (Lang::En, Key::VaultPath) => "Vault File",
        (Lang::Ar, Key::VaultPath) => "ملف الخزنة",
        (Lang::En, Key::Browse) => "Browse",
        (Lang::Ar, Key::Browse) => "تصفح",
        (Lang::En, Key::MasterPassword) => "Master Password",
        (Lang::Ar, Key::MasterPassword) => "كلمة المرور الرئيسية",
        (Lang::En, Key::ConfirmPassword) => "Confirm Password",
        (Lang::Ar, Key::ConfirmPassword) => "تأكيد كلمة المرور",
        (Lang::En, Key::Unlock) => "Unlock",
        (Lang::Ar, Key::Unlock) => "فتح",
        (Lang::En, Key::CreateVault) => "Create V3 Vault",
        (Lang::Ar, Key::CreateVault) => "إنشاء خزنة V3",
        (Lang::En, Key::Unlocking) => "Unlocking...",
        (Lang::Ar, Key::Unlocking) => "جارٍ الفتح...",
        (Lang::En, Key::Creating) => "Creating...",
        (Lang::Ar, Key::Creating) => "جارٍ الإنشاء...",
        (Lang::En, Key::ErrEmptyPath) => "Vault path required",
        (Lang::Ar, Key::ErrEmptyPath) => "مسار الخزنة مطلوب",
        (Lang::En, Key::ErrEmptyPassword) => "Password required",
        (Lang::Ar, Key::ErrEmptyPassword) => "كلمة المرور مطلوبة",
        (Lang::En, Key::ErrPasswordMismatch) => "Passwords do not match",
        (Lang::Ar, Key::ErrPasswordMismatch) => "كلمتا المرور غير متطابقتين",
        (Lang::En, Key::ErrInvalidPassword) => "Invalid password or vault",
        (Lang::Ar, Key::ErrInvalidPassword) => "كلمة المرور خاطئة أو الملف تالف",
        (Lang::En, Key::ErrVaultAlreadyExists) => {
            "A vault already exists at this path. Choose a new file name or switch to Open."
        }
        (Lang::Ar, Key::ErrVaultAlreadyExists) => {
            "توجد خزنة بالفعل في هذا المسار. اختر اسماً جديداً أو انتقل إلى فتح خزنة."
        }
        (Lang::En, Key::ErrAutoLocked) => "Locked due to inactivity",
        (Lang::Ar, Key::ErrAutoLocked) => "تم القفل تلقائياً بعد الخمول",

        (Lang::En, Key::SearchPlaceholder) => "Search...",
        (Lang::Ar, Key::SearchPlaceholder) => "بحث...",
        (Lang::En, Key::AllSections) => "All",
        (Lang::Ar, Key::AllSections) => "الكل",
        (Lang::En, Key::Uncategorized) => "Uncategorized",
        (Lang::Ar, Key::Uncategorized) => "غير مصنف",
        (Lang::En, Key::AddLogin) => "New Login",
        (Lang::Ar, Key::AddLogin) => "حساب جديد",
        (Lang::En, Key::EditLogin) => "Edit Login",
        (Lang::Ar, Key::EditLogin) => "تعديل الحساب",
        (Lang::En, Key::NoMatches) => "No entries",
        (Lang::Ar, Key::NoMatches) => "لا توجد نتائج",
        (Lang::En, Key::SelectEntry) => "Select an entry",
        (Lang::Ar, Key::SelectEntry) => "اختر حساباً للعرض",
        (Lang::En, Key::Edit) => "Edit",
        (Lang::Ar, Key::Edit) => "تعديل",
        (Lang::En, Key::Cancel) => "Cancel",
        (Lang::Ar, Key::Cancel) => "إلغاء",
        (Lang::En, Key::Save) => "Save",
        (Lang::Ar, Key::Save) => "حفظ",
        (Lang::En, Key::Saving) => "Saving...",
        (Lang::Ar, Key::Saving) => "جارٍ الحفظ...",
        (Lang::En, Key::Copy) => "Copy",
        (Lang::Ar, Key::Copy) => "نسخ",
        (Lang::En, Key::Reveal) => "Show",
        (Lang::Ar, Key::Reveal) => "إظهار",
        (Lang::En, Key::Hide) => "Hide",
        (Lang::Ar, Key::Hide) => "إخفاء",
        (Lang::En, Key::ServiceName) => "Service",
        (Lang::Ar, Key::ServiceName) => "الخدمة",
        (Lang::En, Key::UsernameEmail) => "Username / Email",
        (Lang::Ar, Key::UsernameEmail) => "اسم المستخدم / البريد",
        (Lang::En, Key::Password) => "Password",
        (Lang::Ar, Key::Password) => "كلمة المرور",
        (Lang::En, Key::Section) => "Section",
        (Lang::Ar, Key::Section) => "القسم",
        (Lang::En, Key::TotpSecret) => "TOTP Secret / URI",
        (Lang::Ar, Key::TotpSecret) => "مفتاح التحقق الثنائي",
        (Lang::En, Key::Phone) => "Phone",
        (Lang::Ar, Key::Phone) => "الهاتف",
        (Lang::En, Key::Notes) => "Notes",
        (Lang::Ar, Key::Notes) => "ملاحظات",
        (Lang::En, Key::Favorite) => "Favorite",
        (Lang::Ar, Key::Favorite) => "مفضلة",
        (Lang::En, Key::Generate) => "Gen",
        (Lang::Ar, Key::Generate) => "توليد",
        (Lang::En, Key::LastModified) => "Updated",
        (Lang::Ar, Key::LastModified) => "آخر تحديث",
        (Lang::En, Key::BackupCodes) => "Backup Codes",
        (Lang::Ar, Key::BackupCodes) => "رموز الاسترداد",
        (Lang::En, Key::AddCodes) => "Add Codes",
        (Lang::Ar, Key::AddCodes) => "إضافة رموز",
        (Lang::En, Key::PasteCodesPlaceholder) => "Paste codes (comma or space separated)",
        (Lang::Ar, Key::PasteCodesPlaceholder) => "ألصق الرموز مفصولة بمسافة أو فاصلة",
        (Lang::En, Key::MarkUsed) => "Copy & Use",
        (Lang::Ar, Key::MarkUsed) => "نسخ واستخدام",
        (Lang::En, Key::NoBackupCodes) => "No backup codes",
        (Lang::Ar, Key::NoBackupCodes) => "لا توجد رموز استرداد",

        (Lang::En, Key::NoTotpEntries) => "No 2FA secrets",
        (Lang::Ar, Key::NoTotpEntries) => "لا توجد مفاتيح تحقق ثنائي",
        (Lang::En, Key::SecondsLeft) => "s",
        (Lang::Ar, Key::SecondsLeft) => "ث",
        (Lang::En, Key::InvalidSecret) => "Invalid secret",
        (Lang::Ar, Key::InvalidSecret) => "مفتاح غير صالح",

        (Lang::En, Key::HealthScore) => "Score",
        (Lang::Ar, Key::HealthScore) => "الدرجة",
        (Lang::En, Key::Refresh) => "Refresh",
        (Lang::Ar, Key::Refresh) => "تحديث",
        (Lang::En, Key::RunHibp) => "HIBP Scan",
        (Lang::Ar, Key::RunHibp) => "فحص التسريبات",
        (Lang::En, Key::ScanningHibp) => "Scanning...",
        (Lang::Ar, Key::ScanningHibp) => "جارٍ الفحص...",
        (Lang::En, Key::Weak) => "Weak",
        (Lang::Ar, Key::Weak) => "ضعيفة",
        (Lang::En, Key::Reused) => "Reused",
        (Lang::Ar, Key::Reused) => "مكررة",
        (Lang::En, Key::Stale) => "Stale (>180d)",
        (Lang::Ar, Key::Stale) => "قديمة (>180 يوم)",
        (Lang::En, Key::No2fa) => "No 2FA",
        (Lang::Ar, Key::No2fa) => "بدون 2FA",
        (Lang::En, Key::Breached) => "Breached",
        (Lang::Ar, Key::Breached) => "مسرّبة",
        (Lang::En, Key::Clean) => "Clean",
        (Lang::Ar, Key::Clean) => "سليم",
        (Lang::En, Key::ProRequired) => "PRO",
        (Lang::Ar, Key::ProRequired) => "PRO",

        (Lang::En, Key::FullBackup) => "Full Backup (.npbak)",
        (Lang::Ar, Key::FullBackup) => "نسخة كاملة (.npbak)",
        (Lang::En, Key::GranularSync) => "Granular Sync",
        (Lang::Ar, Key::GranularSync) => "نسخ تفصيلي",
        (Lang::En, Key::Exporting) => "Exporting...",
        (Lang::Ar, Key::Exporting) => "جارٍ التصدير...",
        (Lang::En, Key::TargetFolder) => "Target Folder",
        (Lang::Ar, Key::TargetFolder) => "مجلد الحفظ",
        (Lang::En, Key::ExportBackupPassword) => {
            "Backup Password (leave empty to use vault password)"
        }
        (Lang::Ar, Key::ExportBackupPassword) => {
            "كلمة مرور النسخة (اتركها فارغة لاستخدام كلمة مرور الخزنة)"
        }
        (Lang::En, Key::BackupFile) => "Backup File (.npbak)",
        (Lang::Ar, Key::BackupFile) => "ملف النسخة (.npbak)",
        (Lang::En, Key::BackupPassword) => "Backup Password",
        (Lang::Ar, Key::BackupPassword) => "كلمة مرور النسخة",
        (Lang::En, Key::OverwriteConflicts) => "Overwrite existing",
        (Lang::Ar, Key::OverwriteConflicts) => "استبدال الموجود",
        (Lang::En, Key::RestoreBackup) => "Restore",
        (Lang::Ar, Key::RestoreBackup) => "استعادة",
        (Lang::En, Key::Restoring) => "Restoring...",
        (Lang::Ar, Key::Restoring) => "جارٍ الاستعادة...",
        (Lang::En, Key::ExportedFiles) => "Exported",
        (Lang::Ar, Key::ExportedFiles) => "تم التصدير",

        (Lang::En, Key::AddWallet) => "New Wallet",
        (Lang::Ar, Key::AddWallet) => "محفظة جديدة",
        (Lang::En, Key::EditWallet) => "Edit Wallet",
        (Lang::Ar, Key::EditWallet) => "تعديل المحفظة",
        (Lang::En, Key::NoWallets) => "No wallets",
        (Lang::Ar, Key::NoWallets) => "لا توجد محافظ",
        (Lang::En, Key::WalletName) => "Wallet Name",
        (Lang::Ar, Key::WalletName) => "اسم المحفظة",
        (Lang::En, Key::WalletType) => "Type",
        (Lang::Ar, Key::WalletType) => "النوع",
        (Lang::En, Key::TypeCreditCard) => "Credit Card",
        (Lang::Ar, Key::TypeCreditCard) => "بطاقة ائتمان",
        (Lang::En, Key::TypeBankAccount) => "Bank Account",
        (Lang::Ar, Key::TypeBankAccount) => "حساب بنكي",
        (Lang::En, Key::TypeCrypto) => "Crypto",
        (Lang::Ar, Key::TypeCrypto) => "عملات رقمية",
        (Lang::En, Key::AddField) => "+ Field",
        (Lang::Ar, Key::AddField) => "+ حقل",
        (Lang::En, Key::FieldName) => "Label",
        (Lang::Ar, Key::FieldName) => "الاسم",
        (Lang::En, Key::FieldValue) => "Value",
        (Lang::Ar, Key::FieldValue) => "القيمة",
        (Lang::En, Key::SecretField) => "Secret",
        (Lang::Ar, Key::SecretField) => "سري",
        (Lang::En, Key::FieldsCount) => "fields",
        (Lang::Ar, Key::FieldsCount) => "حقول",

        (Lang::En, Key::AddFile) => "Encrypt File",
        (Lang::Ar, Key::AddFile) => "تشفير ملف",
        (Lang::En, Key::ExportFile) => "Export",
        (Lang::Ar, Key::ExportFile) => "تصدير",
        (Lang::En, Key::NoSafeFiles) => "No encrypted files",
        (Lang::Ar, Key::NoSafeFiles) => "لا توجد ملفات مشفرة",
        (Lang::En, Key::FileNotesPlaceholder) => "Notes (optional)",
        (Lang::Ar, Key::FileNotesPlaceholder) => "ملاحظة (اختياري)",
        (Lang::En, Key::ConfirmDelete) => "Confirm Delete",
        (Lang::Ar, Key::ConfirmDelete) => "تأكيد الحذف",
        (Lang::En, Key::Sha256Label) => "SHA-256",
        (Lang::Ar, Key::Sha256Label) => "SHA-256",

        (Lang::En, Key::Language) => "Language",
        (Lang::Ar, Key::Language) => "اللغة",
        (Lang::En, Key::Theme) => "Theme",
        (Lang::Ar, Key::Theme) => "المظهر",
        (Lang::En, Key::AutoLock) => "Auto-Lock",
        (Lang::Ar, Key::AutoLock) => "القفل التلقائي",
        (Lang::En, Key::License) => "Offline Pro License",
        (Lang::Ar, Key::License) => "ترخيص Pro المحلي",
        (Lang::En, Key::ProTier) => "PRO",
        (Lang::Ar, Key::ProTier) => "PRO",
        (Lang::En, Key::LicensedTo) => "Licensed to",
        (Lang::Ar, Key::LicensedTo) => "مرخّص لـ",
        (Lang::En, Key::PlanLabel) => "Plan",
        (Lang::Ar, Key::PlanLabel) => "الخطة",
        (Lang::En, Key::ExpiresLabel) => "Expires",
        (Lang::Ar, Key::ExpiresLabel) => "ينتهي في",
        (Lang::En, Key::Lifetime) => "Lifetime",
        (Lang::Ar, Key::Lifetime) => "مدى الحياة",
        (Lang::En, Key::StatusActive) => "Active",
        (Lang::Ar, Key::StatusActive) => "نشط",
        (Lang::En, Key::StatusExpired) => "Expired",
        (Lang::Ar, Key::StatusExpired) => "منتهي",
        (Lang::En, Key::StatusUnlicensed) => "Unlicensed",
        (Lang::Ar, Key::StatusUnlicensed) => "غير مفعّل",
        (Lang::En, Key::StatusInvalid) => "Invalid",
        (Lang::Ar, Key::StatusInvalid) => "غير صالح",
        (Lang::En, Key::LicenseKeyPlaceholder) => "Paste Ed25519 license key...",
        (Lang::Ar, Key::LicenseKeyPlaceholder) => "ألصق مفتاح الترخيص...",
        (Lang::En, Key::Activate) => "Activate",
        (Lang::Ar, Key::Activate) => "تفعيل",
        (Lang::En, Key::Remove) => "Remove",
        (Lang::Ar, Key::Remove) => "إزالة",

        (Lang::En, Key::ChangePassword) => "Change Master Password",
        (Lang::Ar, Key::ChangePassword) => "تغيير كلمة المرور الرئيسية",
        (Lang::En, Key::CurrentPassword) => "Current Password",
        (Lang::Ar, Key::CurrentPassword) => "كلمة المرور الحالية",
        (Lang::En, Key::NewPassword) => "New Password (8+ chars)",
        (Lang::Ar, Key::NewPassword) => "كلمة المرور الجديدة (8+ أحرف)",
        (Lang::En, Key::ConfirmNewPassword) => "Confirm New Password",
        (Lang::Ar, Key::ConfirmNewPassword) => "تأكيد كلمة المرور الجديدة",
        (Lang::En, Key::UpdatePassword) => "Update Password",
        (Lang::Ar, Key::UpdatePassword) => "تحديث كلمة المرور",
        (Lang::En, Key::UpdatingPassword) => "Updating...",
        (Lang::Ar, Key::UpdatingPassword) => "جارٍ التحديث...",
        (Lang::En, Key::ErrWeakNewPassword) => "Minimum 8 characters",
        (Lang::Ar, Key::ErrWeakNewPassword) => "8 أحرف على الأقل",

        (Lang::En, Key::ToastVaultUnlocked) => "Unlocked",
        (Lang::Ar, Key::ToastVaultUnlocked) => "تم الفتح",
        (Lang::En, Key::ToastVaultCreated) => "Vault created (NPV3)",
        (Lang::Ar, Key::ToastVaultCreated) => "تم إنشاء الخزنة (NPV3)",
        (Lang::En, Key::ToastSaved) => "Saved (NPV3)",
        (Lang::Ar, Key::ToastSaved) => "تم الحفظ (NPV3)",
        (Lang::En, Key::ToastCopied) => "Copied (20s clear)",
        (Lang::Ar, Key::ToastCopied) => "تم النسخ (حذف بعد 20ث)",
        (Lang::En, Key::ToastCodeUsed) => "Copied & marked used",
        (Lang::Ar, Key::ToastCodeUsed) => "تم النسخ ووسم الرمز كمستخدم",
        (Lang::En, Key::ToastLicenseActivated) => "License activated",
        (Lang::Ar, Key::ToastLicenseActivated) => "تم تفعيل الترخيص",
        (Lang::En, Key::ToastLicenseRemoved) => "License removed",
        (Lang::Ar, Key::ToastLicenseRemoved) => "تمت إزالة الترخيص",
        (Lang::En, Key::ToastFileAdded) => "File encrypted",
        (Lang::Ar, Key::ToastFileAdded) => "تم تشفير الملف",
        (Lang::En, Key::ToastFileExported) => "File exported & verified",
        (Lang::Ar, Key::ToastFileExported) => "تم التصدير والتحقق",
        (Lang::En, Key::ToastFileDeleted) => "File deleted",
        (Lang::Ar, Key::ToastFileDeleted) => "تم حذف الملف",
        (Lang::En, Key::ToastPasswordChanged) => "Master password updated",
        (Lang::Ar, Key::ToastPasswordChanged) => "تم تحديث كلمة المرور الرئيسية",
    }
}

/// Text widget with Advanced shaping enabled (Arabic cursive joining, BiDi, font fallback).
/// Never sets `align_x(Right)` on unbounded `Length::Shrink` text to avoid `cosmic-text`
/// `f32::INFINITY` -> `i32::MAX + 1` overflow in `SubpixelBin::new`.
pub fn txt<'a>(s: impl text::IntoFragment<'a>) -> text::Text<'a> {
    text(s).shaping(text::Shaping::Advanced)
}

/// Inline shaped text safe inside `Length::Shrink` containers, rows, buttons, and pills.
pub fn txt_lang<'a>(s: impl text::IntoFragment<'a>, _lang: Lang) -> text::Text<'a> {
    txt(s)
}

/// Full-width bounded block text aligned according to language direction.
/// Safe because `.width(Length::Fill)` guarantees finite layout bounds in `cosmic-text`.
pub fn txt_block<'a>(s: impl text::IntoFragment<'a>, lang: Lang) -> text::Text<'a> {
    text(s)
        .shaping(text::Shaping::Advanced)
        .width(Length::Fill)
        .align_x(lang.text_align())
}

/// Localized inline text widget with Advanced shaping (safe in buttons, rows, and shrink layouts).
pub fn t<'a>(lang: Lang, key: Key) -> text::Text<'a> {
    txt(tr(lang, key))
}

/// Text input aligned for the active language (bounded width, Iced renders alignment safely).
pub fn input<'a, Message: Clone + 'a>(
    placeholder: &str,
    value: &str,
    lang: Lang,
) -> text_input::TextInput<'a, Message> {
    text_input(placeholder, value)
        .width(Length::Fill)
        .align_x(lang.text_align())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_i18n_key_has_non_empty_en_and_ar_translations() {
        for &key in Key::ALL {
            let en = tr(Lang::En, key);
            let ar = tr(Lang::Ar, key);
            assert!(!en.trim().is_empty(), "empty EN translation for {key:?}");
            assert!(!ar.trim().is_empty(), "empty AR translation for {key:?}");
        }
        assert!(!Lang::En.is_rtl());
        assert!(Lang::Ar.is_rtl());
        assert_eq!(Lang::En.text_align(), Horizontal::Left);
        assert_eq!(Lang::Ar.text_align(), Horizontal::Right);
    }
}
