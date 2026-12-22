#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    French,
    Arabic,
}

impl Language {
    pub fn from_preference(value: &str) -> Self {
        match value {
            "French" => Self::French,
            "Arabic" => Self::Arabic,
            _ => Self::English,
        }
    }

    pub fn preference(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::French => "French",
            Self::Arabic => "Arabic",
        }
    }

    pub fn rtl(self) -> bool {
        self == Self::Arabic
    }

    pub fn text(self, english: &'static str) -> &'static str {
        if self == Self::English {
            return english;
        }
        let (french, arabic) = match english {
            "Settings" => ("Paramètres", "الإعدادات"),
            "Back" => ("Retour", "رجوع"),
            "Turns off camera and microphone" => ("Coupe la caméra et le micro", "يوقف الكاميرا والميكروفون"),
            "Camera and microphone are off" => ("Caméra et micro coupés", "الكاميرا والميكروفون متوقفان"),
            "On until {0}" => ("Activé jusqu’à {0}", "مفعّل حتى {0}"),
            "Windows settings" => ("Paramètres Windows", "إعدادات ويندوز"),
            "Theme" => ("Thème", "السمة"),
            "Camera" => ("Caméra", "الكاميرا"),
            "Microphone" => ("Micro", "الميكروفون"),
            "Wi-Fi" => ("Wi-Fi", "واي فاي"),
            "Exit" => ("Quitter", "إنهاء"),
            "Version 1.0" => ("Version 1.0", "الإصدار 1.0"),
            "Built by Yamen Alshafai" => ("Créé par Yamen Alshafai", "تطوير Yamen Alshafai"),
            "Written in Rust" => ("Écrit en Rust", "مكتوب بلغة Rust"),
            "100% native ARM64" => ("100 % natif ARM64", "ARM64 أصلي بنسبة 100%"),
            "Open source, MIT License" => ("Logiciel libre, licence MIT", "مفتوح المصدر برخصة MIT"),
            "Everything stays on this PC. There is no account, telemetry or background service." => (
                "Tout reste sur ce PC, sans compte, sans télémétrie et sans service en arrière-plan.",
                "يبقى كل شيء على هذا الحاسوب، دون حساب أو إرسال بيانات أو خدمة في الخلفية.",
            ),
            "Camera access" => ("Accès à la caméra", "الوصول إلى الكاميرا"),
            "Microphone access" => ("Accès au microphone", "الوصول إلى الميكروفون"),
            "Start with Windows" => ("Démarrer avec Windows", "التشغيل مع ويندوز"),
            "Privacy mode" => ("Mode confidentialité", "وضع الخصوصية"),
            "Temporary access" => ("Accès temporaire", "وصول مؤقت"),
            "Minutes" => ("Minutes", "الدقائق"),
            "Decrease minutes" => ("Réduire la durée", "تقليل الدقائق"),
            "Increase minutes" => ("Augmenter la durée", "زيادة الدقائق"),
            "Ends around {0}" => ("Se termine vers {0}", "ينتهي نحو {0}"),
            "Enter a duration from 1 to 1440 minutes." => (
                "Saisissez une durée de 1 à 1 440 minutes.",
                "أدخل مدة من دقيقة إلى ١٤٤٠ دقيقة.",
            ),
            "{0} minutes" => ("{0} minutes", "{0} دقيقة"),
            "Start timer" => ("Démarrer", "بدء المؤقت"),
            "Update timer" => ("Modifier la durée", "تحديث المؤقت"),
            "End now" => ("Arrêter", "إنهاء الآن"),
            "Access turns off when the timer ends. Keep Quiet Switch running." => (
                "L’accès se coupe à la fin du délai. Laissez Quiet Switch ouvert.",
                "يتوقف الوصول عند انتهاء المدة. أبقِ Quiet Switch قيد التشغيل.",
            ),
            "Temporary access turns the selected control off at the end of its timer. Keep Quiet Switch running until then. Windows may ask for administrator approval when camera or microphone access changes." => {
                (
                    "L’accès temporaire désactive la commande choisie à la fin du minuteur. Laissez Quiet Switch ouvert jusque-là. Windows peut demander l’autorisation d’un administrateur pour modifier l’accès à la caméra ou au microphone.",
                    "يوقف الوصول المؤقت الخيار المحدّد عند انتهاء المؤقت. أبقِ التطبيق قيد التشغيل حتى ذلك الحين. قد يطلب ويندوز موافقة مسؤول عند تغيير الوصول إلى الكاميرا أو الميكروفون.",
                )
            }
            "System" => ("Système", "النظام"),
            "Light" => ("Clair", "فاتح"),
            "Dark" => ("Sombre", "داكن"),
            "Language" => ("Langue", "اللغة"),
            "Keyboard shortcut" => ("Raccourci clavier", "اختصار لوحة المفاتيح"),
            "Pin panel open" => ("Épingler le panneau", "تثبيت اللوحة مفتوحة"),
            "Unpin panel" => ("Désépingler le panneau", "إلغاء تثبيت اللوحة"),
            "Open Windows Settings" => ("Ouvrir les paramètres Windows", "فتح إعدادات ويندوز"),
            "About" => ("À propos", "حول التطبيق"),
            "On" => ("Activé", "مفعّل"),
            "Off" => ("Désactivé", "متوقف"),
            "Mixed" => ("Mixte", "مختلط"),
            "Unavailable" => ("Indisponible", "غير متاح"),
            "Changing…" => ("Modification…", "جارٍ التغيير…"),
            "Could not change {0}" => ("Impossible de modifier {0}", "تعذّر تغيير {0}"),
            "Privacy mode applied" => ("Mode confidentialité activé", "تم تفعيل وضع الخصوصية"),
            "Privacy mode undone" => ("Mode confidentialité annulé", "تم التراجع عن وضع الخصوصية"),
            "Keyboard shortcut is already in use." => (
                "Ce raccourci clavier est déjà utilisé.",
                "اختصار لوحة المفاتيح مستخدم بالفعل.",
            ),
            "Windows could not open this settings page." => (
                "Windows n’a pas pu ouvrir cette page.",
                "تعذّر على ويندوز فتح صفحة الإعدادات.",
            ),
            "Quiet Switch on GitHub" => ("Quiet Switch sur GitHub", "Quiet Switch على GitHub"),
            "Could not open GitHub." => ("Impossible d’ouvrir GitHub.", "تعذّر فتح GitHub."),
            "Quiet Switch controls Wi-Fi and device-wide camera and microphone access from the Windows notification area." => {
                (
                    "Quiet Switch contrôle le Wi-Fi et l’accès global à la caméra et au microphone depuis la zone de notification Windows.",
                    "يتيح Quiet Switch التحكم في Wi‑Fi وفي الوصول إلى الكاميرا والميكروفون على مستوى الجهاز من منطقة الإعلام في ويندوز.",
                )
            }
            "Windows reported an error" => ("Windows a signalé une erreur", "أبلغ ويندوز عن خطأ"),
            "Windows did not confirm the requested state." => (
                "Windows n’a pas confirmé l’état demandé.",
                "لم يؤكد ويندوز الحالة المطلوبة.",
            ),
            "Administrator approval was canceled." => (
                "L’autorisation administrateur a été annulée.",
                "أُلغيت موافقة المسؤول.",
            ),
            "Unable to save the preference." => (
                "Impossible d’enregistrer la préférence.",
                "تعذّر حفظ التفضيل.",
            ),
            _ => return english,
        };
        match self {
            Self::French => french,
            _ => arabic,
        }
    }
}
