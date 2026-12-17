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
            "Camera access" => ("Accès à la caméra", "الوصول إلى الكاميرا"),
            "Microphone access" => ("Accès au microphone", "الوصول إلى الميكروفون"),
            "Start with Windows" => ("Démarrer avec Windows", "التشغيل مع ويندوز"),
            "Privacy mode" => ("Mode confidentialité", "وضع الخصوصية"),
            "Undo privacy mode" => ("Annuler le mode confidentialité", "التراجع عن وضع الخصوصية"),
            "Temporary access" => ("Accès temporaire", "وصول مؤقت"),
            "Minutes" => ("Minutes", "الدقائق"),
            "Decrease minutes" => ("Réduire la durée", "تقليل الدقائق"),
            "Increase minutes" => ("Augmenter la durée", "زيادة الدقائق"),
            "Ends around {0}" => ("Se termine vers {0}", "ينتهي نحو {0}"),
            "Enter a duration from 1 to 1440 minutes." => (
                "Saisissez une durée de 1 à 1 440 minutes.",
                "أدخل مدة من دقيقة إلى ١٤٤٠ دقيقة.",
            ),
            "Use the tray icon to control Wi-Fi, camera, and microphone. Appearance changes the theme, and Start with Windows launches this copy at sign-in." => {
                (
                    "L’icône de notification contrôle le Wi-Fi, la caméra et le micro. Apparence change le thème. Démarrer avec Windows lance cette copie à la connexion.",
                    "استخدم أيقونة الإشعارات للتحكم في الواي فاي والكاميرا والميكروفون. يغيّر المظهر السمة، ويشغّل خيار التشغيل مع ويندوز هذه النسخة عند تسجيل الدخول.",
                )
            }
            "Use Temporary access to set an end time for Wi-Fi, camera, or microphone access. Keep Quiet Switch running until the timer ends." => {
                (
                    "Utilisez Accès temporaire pour définir une heure de fin pour le Wi-Fi, la caméra ou le micro. Laissez Quiet Switch ouvert jusqu’à la fin du minuteur.",
                    "استخدم الوصول المؤقت لتحديد وقت انتهاء الواي فاي أو الكاميرا أو الميكروفون. أبقِ Quiet Switch قيد التشغيل حتى ينتهي المؤقت.",
                )
            }
            "{0} minutes" => ("{0} minutes", "{0} دقيقة"),
            "Start timer" => ("Démarrer", "بدء المؤقت"),
            "Update timer" => ("Modifier la durée", "تحديث المؤقت"),
            "End now" => ("Arrêter", "إنهاء الآن"),
            "Cancel" => ("Annuler", "إلغاء"),
            "Access turns off when the timer ends. Keep Quiet Switch running." => (
                "L’accès se coupe à la fin du délai. Laissez Quiet Switch ouvert.",
                "يتوقف الوصول عند انتهاء المدة. أبقِ Quiet Switch قيد التشغيل.",
            ),
            "{0} until {1}" => ("{0} jusqu’à {1}", "{0} حتى {1}"),
            "Overview" => ("Présentation", "نظرة عامة"),
            "Diagnostics" => ("Diagnostics", "التشخيص"),
            "Hover over or select the tray icon. Use Appearance to choose a theme and Start with Windows to launch this copy at sign-in." => {
                (
                    "Survolez ou sélectionnez l’icône de notification. Utilisez Apparence pour choisir un thème et Démarrer avec Windows pour ouvrir cette copie à la connexion.",
                    "مرّر المؤشر فوق أيقونة الإشعارات أو حدّدها. اختر سمة من المظهر، واستخدم التشغيل مع ويندوز لفتح هذه النسخة عند تسجيل الدخول.",
                )
            }
            "For temporary Wi-Fi, camera, or microphone access, enter 1 to 1440 minutes or choose a preset. Select an active timer to update it or end access now." => {
                (
                    "Pour activer temporairement le Wi-Fi, la caméra ou le micro, saisissez de 1 à 1 440 minutes ou choisissez un préréglage. Sélectionnez un minuteur actif pour le modifier ou arrêter l’accès.",
                    "لتشغيل الواي فاي أو الكاميرا أو الميكروفون مؤقتًا، أدخل مدة من دقيقة إلى ١٤٤٠ دقيقة أو اختر مدة جاهزة. حدّد مؤقتًا نشطًا لتعديله أو لإنهاء الوصول فورًا.",
                )
            }
            "Quiet Switch is open source under the MIT License." => (
                "Quiet Switch est un logiciel libre sous licence MIT.",
                "Quiet Switch مفتوح المصدر بموجب رخصة MIT.",
            ),
            "Open the tray panel to switch Wi-Fi on or off and change Windows camera or microphone access. Privacy Mode turns off camera and microphone access together." => {
                (
                    "Ouvrez le panneau de notification pour activer ou couper le Wi-Fi et modifier l’accès Windows à la caméra ou au microphone. Le mode confidentialité coupe les deux accès ensemble.",
                    "افتح لوحة الإشعارات لتشغيل الواي فاي أو إيقافه وتغيير وصول ويندوز إلى الكاميرا أو الميكروفون. يوقف وضع الخصوصية الوصول إليهما معًا.",
                )
            }
            "Temporary access turns the selected control off at the end of its timer. Keep Quiet Switch running until then. Windows may ask for administrator approval when camera or microphone access changes." => {
                (
                    "L’accès temporaire désactive la commande choisie à la fin du minuteur. Laissez Quiet Switch ouvert jusque-là. Windows peut demander l’autorisation d’un administrateur pour modifier l’accès à la caméra ou au microphone.",
                    "يوقف الوصول المؤقت الخيار المحدّد عند انتهاء المؤقت. أبقِ Quiet Switch قيد التشغيل حتى ذلك الحين. قد يطلب ويندوز موافقة مسؤول عند تغيير الوصول إلى الكاميرا أو الميكروفون.",
                )
            }
            "The portable edition includes its runtime. Quiet Switch runs locally in the tray without an account, telemetry, or an installed background service. Start with Windows is optional." => {
                (
                    "L’édition portable inclut son environnement d’exécution. Quiet Switch s’exécute localement dans la zone de notification, sans compte, sans télémétrie et sans service installé en arrière-plan. Le démarrage avec Windows est facultatif.",
                    "تتضمن النسخة المحمولة بيئة التشغيل اللازمة. يعمل Quiet Switch محليًا في منطقة الإشعارات دون حساب أو إرسال بيانات الاستخدام أو تثبيت خدمة في الخلفية. التشغيل مع ويندوز اختياري.",
                )
            }
            "Camera until {0}" => ("Caméra jusqu’à {0}", "الكاميرا حتى {0}"),
            "Microphone until {0}" => ("Micro jusqu’à {0}", "الميكروفون حتى {0}"),
            "Panel options" => ("Options du panneau", "خيارات اللوحة"),
            "Appearance" => ("Apparence", "المظهر"),
            "System" => ("Système", "النظام"),
            "Light" => ("Clair", "فاتح"),
            "Dark" => ("Sombre", "داكن"),
            "Language" => ("Langue", "اللغة"),
            "Keyboard shortcut" => ("Raccourci clavier", "اختصار لوحة المفاتيح"),
            "Pin panel open" => ("Épingler le panneau", "تثبيت اللوحة مفتوحة"),
            "Unpin panel" => ("Désépingler le panneau", "إلغاء تثبيت اللوحة"),
            "Open Windows Settings" => ("Ouvrir les paramètres Windows", "فتح إعدادات ويندوز"),
            "About" => ("À propos", "حول التطبيق"),
            "About Quiet Switch" => ("À propos de Quiet Switch", "حول Quiet Switch"),
            "Exit Quiet Switch" => ("Quitter Quiet Switch", "إنهاء Quiet Switch"),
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
            "Copy diagnostics" => ("Copier le diagnostic", "نسخ معلومات التشخيص"),
            "Copied" => ("Copié", "تم النسخ"),
            "Clipboard unavailable" => ("Presse-papiers indisponible", "الحافظة غير متاحة"),
            "Close" => ("Fermer", "إغلاق"),
            "Quiet Switch on GitHub" => ("Quiet Switch sur GitHub", "Quiet Switch على GitHub"),
            "Could not open GitHub." => ("Impossible d’ouvrir GitHub.", "تعذّر فتح GitHub."),
            "Version 0.1" => ("Version 0.1", "الإصدار 0.1"),
            "Quiet Switch controls Wi-Fi and device-wide camera and microphone access from the Windows notification area." => {
                (
                    "Quiet Switch contrôle le Wi-Fi et l’accès global à la caméra et au microphone depuis la zone de notification Windows.",
                    "يتيح Quiet Switch التحكم في Wi‑Fi وفي الوصول إلى الكاميرا والميكروفون على مستوى الجهاز من منطقة الإعلام في ويندوز.",
                )
            }
            "Use Privacy Mode to turn off camera and microphone access together. Windows may ask for administrator approval." => {
                (
                    "Le mode confidentialité coupe l’accès à la caméra et au microphone. Windows peut demander une autorisation administrateur.",
                    "أوقف الوصول إلى الكاميرا والميكروفون معًا باستخدام وضع الخصوصية. قد يطلب ويندوز موافقة المسؤول.",
                )
            }
            "Temporary access: keep Quiet Switch running. Windows may ask for approval again when the timer expires." => {
                (
                    "Pour l’accès temporaire, laissez Quiet Switch ouvert. Windows peut redemander une autorisation à la fin du délai.",
                    "للوصول المؤقت، أبقِ Quiet Switch قيد التشغيل. قد يطلب ويندوز الموافقة مجددًا عند انتهاء المدة.",
                )
            }
            "Temporary access scheduled until {0}." => (
                "Accès temporaire prévu jusqu’à {0}.",
                "الوصول المؤقت مجدول حتى {0}.",
            ),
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
            "Device-wide camera and microphone settings" => (
                "Accès global à la caméra et au microphone",
                "إعدادات الوصول إلى الكاميرا والميكروفون",
            ),
            "Windows may request approval when temporary access ends." => (
                "Windows peut demander une autorisation à la fin de l’accès temporaire.",
                "قد يطلب ويندوز الموافقة عند انتهاء الوصول المؤقت.",
            ),
            _ => return english,
        };
        match self {
            Self::French => french,
            _ => arabic,
        }
    }
}
