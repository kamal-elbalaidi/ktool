//! English, French and Arabic copy for Ktool.

use crate::model::{Operation, Tab};

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    En,
    Fr,
    Ar,
}

impl Lang {
    pub fn rtl(self) -> bool {
        matches!(self, Self::Ar)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Fr => "FR",
            Self::Ar => "ع",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Fr => "Français",
            Self::Ar => "العربية",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::En, Self::Fr, Self::Ar]
    }
}

const STRINGS: &[(&str, &str, &str, &str)] = &[
    ("nav.tagline", "MEDIA STUDIO", "STUDIO MÉDIA", "استوديو الوسائط"),
    ("nav.wheel", "Wheel", "Roue", "العجلة"),
    ("brand.tagline", "DROP STUDIO", "STUDIO DU DROP", "استوديو الإفلات"),
    ("hero.title", "One drop. Every format.", "Un dépôt. Tous les formats.", "إفلات واحد، كل الصيغ."),
    (
        "hero.sub",
        "Drop your files on the orb, pick a move around the ring, and Ktool shapes them — all on this device.",
        "Déposez vos fichiers sur l'orbe, choisissez un geste autour de l'anneau et Ktool les transforme — tout sur cet appareil.",
        "أفلت ملفاتك على الكرة، اختر حركة من الحلقة، وسيحوّلها Ktool — كل ذلك على جهازك.",
    ),
    ("wheel.pick", "Pick a move", "Choisissez un geste", "اختر حركة"),
    ("wheel.steps", "Drop · Pick · Done", "Déposer · Choisir · Terminé", "أفلت · اختر · تم"),
    ("wheel.empty", "Drop files", "Déposez des fichiers", "أفلت الملفات"),
    ("wheel.browse", "or click to browse", "ou cliquez pour parcourir", "أو انقر للتصفح"),
    ("wheel.ready", "files ready", "fichiers prêts", "ملفات جاهزة"),
    ("wheel.one_ready", "file ready", "fichier prêt", "ملف جاهز"),
    ("wheel.let_go", "Let go to add", "Relâchez pour ajouter", "أفلت للإضافة"),
    ("tray.title", "This drop", "Ce lot", "هذه الدفعة"),
    (
        "tray.private",
        "Files never leave this device",
        "Vos fichiers ne quittent jamais cet appareil",
        "ملفاتك لا تغادر هذا الجهاز",
    ),
    ("tray.add", "Add files", "Ajouter", "إضافة"),
    ("tray.empty", "Nothing dropped yet", "Rien pour l'instant", "لا شيء بعد"),
    (
        "tray.empty_sub",
        "Drop your files on the orb, or add them here.",
        "Déposez vos fichiers sur l'orbe, ou ajoutez-les ici.",
        "أفلت ملفاتك على الكرة أو أضفها هنا.",
    ),
    (
        "tray.order_hint",
        "Use the arrows to set the merge order.",
        "Utilisez les flèches pour définir l'ordre de fusion.",
        "استخدم الأسهم لترتيب الدمج.",
    ),
    ("settings.accent", "Accent", "Couleur d'accent", "لون التمييز"),
    (
        "settings.accent_note",
        "One colour, carried through both themes.",
        "Une couleur, reprise dans les deux thèmes.",
        "لون واحد ينعكس على المظهرين.",
    ),
    ("accent.teal", "Teal ink", "Encre turquoise", "حبر فيروزي"),
    ("accent.ultramarine", "Ultramarine", "Outremer", "أزرق نيلي"),
    ("accent.green", "Green", "Vert", "أخضر"),
    ("accent.magenta", "Magenta", "Magenta", "أرجواني"),
    ("accent.yellow", "Yellow", "Jaune", "أصفر"),
    ("action.move", "Pick a move", "Choisissez un geste", "اختر حركة"),
    ("action.drop_hint", "Drop files to begin", "Déposez des fichiers", "أفلت الملفات للبدء"),
    ("nav.studio", "Studio", "Studio", "الاستوديو"),
    ("nav.print", "Print", "Imprimer", "طباعة"),
    ("nav.tools", "Tools", "Outils", "الأدوات"),
    ("nav.activity", "Activity", "Activité", "النشاط"),
    ("nav.notifications", "Notifications", "Notifications", "الإشعارات"),
    ("nav.settings", "Settings", "Réglages", "الإعدادات"),
    ("nav.footer", "Private by design", "Privé par nature", "خاص بطبيعته"),
    (
        "studio.title",
        "Convert anything. Merge everything.",
        "Convertissez tout. Fusionnez tout.",
        "حوّل كل شيء، وادمج كل شيء.",
    ),
    (
        "studio.sub",
        "Drop images, video, audio or documents — choose a format and Ktool does the rest.",
        "Déposez des images, des vidéos, des audios ou des documents — choisissez un format et Ktool fait le reste.",
        "أضف صورًا أو فيديوهات أو صوتيات أو مستندات — اختر الصيغة ودع Ktool يتولى الباقي.",
    ),
    ("drop.title", "Drop your files here", "Déposez vos fichiers ici", "أفلت ملفاتك هنا"),
    (
        "drop.sub",
        "or browse from your computer",
        "ou parcourez votre ordinateur",
        "أو تصفّح من جهازك",
    ),
    ("drop.browse", "Browse files", "Parcourir", "تصفّح الملفات"),
    (
        "drop.types",
        "Images · Video · Audio · PDF · Archives",
        "Images · Vidéo · Audio · PDF · Archives",
        "صور · فيديو · صوتيات · PDF · أرشيف",
    ),
    ("queue.title", "This batch", "Ce lot", "هذه الدفعة"),
    ("queue.empty", "No files yet", "Aucun fichier", "لا توجد ملفات بعد"),
    (
        "queue.empty_sub",
        "Add images, video, audio or documents to begin.",
        "Ajoutez images, vidéos, audios ou documents pour commencer.",
        "أضف صورًا أو فيديو أو صوتيات أو مستندات للبدء.",
    ),
    ("queue.clear", "Clear", "Effacer", "مسح"),
    ("action.title", "Action", "Action", "الإجراء"),
    ("action.images", "Images", "Images", "الصور"),
    ("action.video", "Video", "Vidéo", "الفيديو"),
    ("action.audio", "Audio", "Audio", "الصوتيات"),
    ("action.documents", "Documents", "Documents", "المستندات"),
    ("tab.images", "Images", "Images", "صور"),
    ("tab.video", "Video", "Vidéo", "فيديو"),
    ("tab.audio", "Audio", "Audio", "صوت"),
    ("tab.documents", "Docs", "Docs", "مستندات"),
    ("action.convert", "Convert", "Convertir", "تحويل"),
    ("action.compress", "Compress", "Compresser", "ضغط"),
    ("action.resize", "Resize", "Redimensionner", "تغيير الحجم"),
    ("action.topdf", "Images to PDF", "Images en PDF", "صور إلى PDF"),
    ("action.merge_media", "Merge", "Fusionner", "دمج"),
    ("action.extract_audio", "Extract audio", "Extraire l'audio", "استخراج الصوت"),
    ("action.merge_pdf", "Merge PDF", "Fusionner le PDF", "دمج PDF"),
    ("action.split", "Split PDF", "Diviser le PDF", "تقسيم PDF"),
    ("action.zip", "Zip batch", "Archiver le lot", "ضغط الدفعة"),
    ("action.extract", "Extract text", "Extraire le texte", "استخراج النص"),
    ("action.pdf_images", "PDF to images", "PDF en images", "PDF إلى صور"),
    ("action.rotate", "Rotate PDF", "Pivoter le PDF", "تدوير PDF"),
    (
        "action.convert_sub",
        "Change the file format",
        "Changez le format du fichier",
        "غيّر صيغة الملف",
    ),
    (
        "action.compress_sub",
        "Smaller files, same look",
        "Plus léger, même allure",
        "ملفات أصغر بالمظهر نفسه",
    ),
    (
        "action.resize_sub",
        "Any width, height or percentage",
        "Largeur, hauteur ou pourcentage libre",
        "أي عرض وارتفاع أو نسبة",
    ),
    (
        "action.topdf_sub",
        "One tidy PDF from many images",
        "Un PDF propre à partir de plusieurs images",
        "ملف PDF واحد من عدة صور",
    ),
    (
        "action.merge_media_sub",
        "Join several files into one",
        "Réunissez plusieurs fichiers en un seul",
        "اجمع عدة ملفات في ملف واحد",
    ),
    (
        "action.extract_audio_sub",
        "Pull the soundtrack out of a video",
        "Extrayez la bande-son d'une vidéo",
        "استخرج الصوت من الفيديو",
    ),
    (
        "action.merge_pdf_sub",
        "One clean document from many.",
        "Un document unique à partir de plusieurs.",
        "مستند واحد من عدة ملفات.",
    ),
    (
        "action.split_sub",
        "Every page becomes its own file.",
        "Chaque page devient un fichier.",
        "كل صفحة تصبح ملفًا مستقلًا.",
    ),
    (
        "action.zip_sub",
        "Bundle the whole batch together.",
        "Rassemblez tout le lot.",
        "اجمع الدفعة كاملة.",
    ),
    (
        "action.extract_sub",
        "Choose TXT, Markdown, CSV or JSON.",
        "Choisissez TXT, Markdown, CSV ou JSON.",
        "اختر TXT أو Markdown أو CSV أو JSON.",
    ),
    (
        "action.pdf_images_sub",
        "Save every page as a picture.",
        "Enregistrez chaque page comme une image.",
        "احفظ كل صفحة كصورة.",
    ),
    (
        "action.rotate_sub",
        "Turn pages a quarter, half or three quarters.",
        "Faites pivoter d'un quart, d'un demi ou de trois quarts de tour.",
        "أدر الصفحات ربع أو نصف أو ثلاثة أرباع دورة.",
    ),
    ("action.rotation", "Rotation", "Rotation", "الدوران"),
    ("action.strip_meta", "Remove metadata", "Retirer les métadonnées", "إزالة البيانات الوصفية"),
    (
        "action.strip_meta_sub",
        "Erase every hidden tag from any file",
        "Effacez chaque étiquette cachée de tout fichier",
        "امسح كل العلامات المخفية من أي ملف",
    ),
    (
        "strip.note",
        "Every hidden tag is removed: camera and GPS data, author, software, dates, comments and thumbnails. The file keeps its format and nothing is re-encoded.",
        "Chaque étiquette cachée est effacée : données de l'appareil et GPS, auteur, logiciel, dates, commentaires et vignettes. Le fichier garde son format et rien n'est ré-encodé.",
        "تُمسح كل العلامات المخفية: بيانات الكاميرا والموقع، والكاتب، والبرنامج، والتواريخ، والتعليقات، والمصغرات. يحتفظ الملف بصيغته دون إعادة ترميز.",
    ),
    (
        "strip.formats",
        "Pictures · PDF · Music · Video · Archives · and more",
        "Images · PDF · Musique · Vidéo · Archives · et plus",
        "صور · PDF · موسيقى · فيديو · أرشيف · وغيرها",
    ),
    ("strip.ready", "Clean copy, original format", "Copie propre, format d'origine", "نسخة نظيفة بالصيغة الأصلية"),
    ("resize.popup_title", "Set the size", "Définir la taille", "اضبط الحجم"),
    (
        "resize.popup_sub",
        "Drag on the preview or type exact numbers.",
        "Tirez sur l'aperçu ou saisissez des valeurs exactes.",
        "اسحب على المعاينة أو أدخل أرقامًا دقيقة.",
    ),
    (
        "resize.editor_hint",
        "Drag a corner to resize · drag the round knob to rotate",
        "Tirez un coin pour redimensionner · faites pivoter le bouton rond",
        "اسحب أي زاوية لتغيير الحجم · واسحب المقبض الدائري للتدوير",
    ),
    ("resize.angle", "Angle", "Angle", "الزاوية"),
    ("resize.reset", "Reset", "Réinitialiser", "إعادة ضبط"),
    ("resize.sample", "Sample preview", "Aperçu d'exemple", "معاينة تجريبية"),
    (
        "rotate.dial_hint",
        "Drag the dial or tap it to turn every page.",
        "Faites tourner le cadran ou touchez-le pour pivoter chaque page.",
        "اسحب القرص أو انقر عليه لتدوير كل صفحة.",
    ),
    ("rotate.page", "Page preview", "Aperçu de la page", "معاينة الصفحة"),
    ("resize.apply", "Apply", "Appliquer", "تطبيق"),
    ("resize.close", "Close", "Fermer", "إغلاق"),
    (
        "resize.open",
        "Open size window",
        "Ouvrir la fenêtre de taille",
        "فتح نافذة الحجم",
    ),
    ("action.format", "Format", "Format", "الصيغة"),
    ("action.text_format", "Text format", "Format texte", "صيغة النص"),
    ("action.quality", "Quality", "Qualité", "الجودة"),
    ("action.lossless", "Lossless", "Sans perte", "دون فقد"),
    ("action.width", "Width", "Largeur", "العرض"),
    ("action.height", "Height", "Hauteur", "الارتفاع"),
    ("action.percent", "Scale", "Échelle", "المقياس"),
    ("action.size", "Size", "Taille", "الحجم"),
    (
        "action.resize_hint",
        "Set a box, exact pixels or a percentage.",
        "Choisissez un cadre, des pixels exacts ou un pourcentage.",
        "حدّد إطارًا أو أبعادًا دقيقة أو نسبة مئوية.",
    ),
    ("resize.fit", "Fit", "Ajuster", "احتواء"),
    ("resize.fill", "Fill", "Remplir", "ملء"),
    ("resize.stretch", "Stretch", "Étirer", "تمديد"),
    ("resize.percent", "Percent", "Pourcentage", "نسبة"),
    (
        "action.strip",
        "Strip metadata",
        "Supprimer les métadonnées",
        "إزالة البيانات الوصفية",
    ),
    (
        "action.strip_sub",
        "Remove EXIF, GPS and camera data",
        "Supprime les données EXIF, GPS et appareil photo",
        "إزالة بيانات الكاميرا والموقع",
    ),
    ("action.output", "Save to", "Enregistrer dans", "الحفظ في"),
    ("action.change", "Change", "Modifier", "تغيير"),
    ("action.engine", "Media engine", "Moteur média", "محرك الوسائط"),
    (
        "action.engine_ready",
        "Ready for video and audio",
        "Prêt pour la vidéo et l'audio",
        "جاهز للفيديو والصوت",
    ),
    (
        "action.engine_auto",
        "Installs once on the first media job",
        "S'installe une fois à la première tâche média",
        "يُثبّت مرة واحدة عند أول مهمة وسائط",
    ),
    (
        "tools.title",
        "Small tools, big relief.",
        "De petits outils, un grand soulagement.",
        "أدوات صغيرة، راحة كبيرة.",
    ),
    (
        "tools.sub",
        "Focused utilities for the files that pile up.",
        "Des utilitaires ciblés pour les fichiers qui s'accumulent.",
        "أدوات مركّزة للملفات المتراكمة.",
    ),
    ("tools.use", "Use tool", "Utiliser", "استخدم الأداة"),
    (
        "tool.merge.desc",
        "Combine several PDFs into one clean document.",
        "Réunissez plusieurs PDF en un document unique.",
        "اجمع عدة مستندات في ملف واحد.",
    ),
    (
        "tool.split.desc",
        "Give every page its own PDF file.",
        "Séparez chaque page dans son propre fichier PDF.",
        "امنح كل صفحة ملفًا مستقلًا.",
    ),
    (
        "tool.topdf.desc",
        "Turn a stack of images into one PDF.",
        "Transformez une pile d'images en un seul PDF.",
        "حوّل مجموعة صور إلى ملف PDF واحد.",
    ),
    (
        "tool.video.title",
        "Merge video",
        "Fusionner la vidéo",
        "دمج الفيديو",
    ),
    (
        "tool.audio.title",
        "Merge audio",
        "Fusionner l'audio",
        "دمج الصوت",
    ),
    (
        "tool.video.desc",
        "Join video clips into one smooth file.",
        "Réunissez des clips vidéo en un seul fichier.",
        "اجمع مقاطع الفيديو في ملف واحد.",
    ),
    (
        "tool.audio.desc",
        "Join recordings into a single track.",
        "Réunissez des enregistrements en une seule piste.",
        "اجمع التسجيلات في مقطع واحد.",
    ),
    (
        "tool.zip.desc",
        "Bundle the whole batch into a single archive.",
        "Rassemblez tout le lot dans une seule archive.",
        "اجمع الدفعة كاملة في أرشيف واحد.",
    ),
    (
        "tool.extract.desc",
        "Pull selectable text out of your PDFs.",
        "Extrayez le texte sélectionnable de vos PDF.",
        "استخرج النص القابل للتحديد من مستنداتك.",
    ),
    ("activity.title", "Activity", "Activité", "النشاط"),
    (
        "activity.sub",
        "Every operation leaves a quiet trace here.",
        "Chaque opération laisse une trace ici.",
        "كل عملية تترك أثرًا هنا.",
    ),
    ("activity.empty", "Nothing here yet", "Rien pour l'instant", "لا يوجد شيء بعد"),
    (
        "activity.empty_sub",
        "Finished jobs will appear in this list.",
        "Les tâches terminées apparaîtront ici.",
        "ستظهر المهام المكتملة في هذه القائمة.",
    ),
    ("activity.clear", "Clear history", "Vider l'historique", "مسح السجل"),
    ("settings.title", "Make it yours.", "À votre façon.", "اجعله على ذوقك."),
    (
        "settings.sub",
        "Appearance, language and where your files land.",
        "Apparence, langue et destination des fichiers.",
        "المظهر واللغة ومكان حفظ ملفاتك.",
    ),
    ("settings.appearance", "Appearance", "Apparence", "المظهر"),
    ("settings.font", "Text size", "Taille du texte", "حجم الخط"),
    (
        "settings.font_note",
        "Scales text and controls across Ktool.",
        "Ajuste le texte et les contrôles dans Ktool.",
        "يكبّر النصوص والعناصر في كل Ktool.",
    ),
    ("font.small", "Small", "Petit", "صغير"),
    ("font.normal", "Normal", "Normal", "عادي"),
    ("font.large", "Large", "Grand", "كبير"),
    ("font.xlarge", "XL", "XL", "كبير جدًا"),
    ("settings.dark", "Dark", "Sombre", "داكن"),
    ("settings.light", "Light", "Clair", "فاتح"),
    ("settings.language", "Language", "Langue", "اللغة"),
    ("settings.output", "Output folder", "Dossier de sortie", "مجلد الحفظ"),
    ("settings.change", "Change", "Modifier", "تغيير"),
    ("settings.engine", "Media engine", "Moteur média", "محرك الوسائط"),
    (
        "settings.engine_note",
        "Video and audio conversion uses FFmpeg. Ktool installs it once, on this device, the first time you need it.",
        "La conversion vidéo et audio utilise FFmpeg. Ktool l'installe une fois, sur cet appareil, au premier besoin.",
        "يستخدم تحويل الفيديو والصوت محرك FFmpeg. يثبّته Ktool مرة واحدة على جهازك عند الحاجة الأولى.",
    ),
    ("settings.about", "About Ktool", "À propos de Ktool", "حول Ktool"),
    (
        "settings.about_text",
        "A fast, private media studio built entirely in Rust. Convert, compress and merge images, video, audio and documents without uploading anything.",
        "Un studio média rapide et privé, entièrement écrit en Rust. Convertissez, compressez et fusionnez images, vidéos, audios et documents sans rien envoyer.",
        "استوديو وسائط سريع وخاص مكتوب بالكامل بلغة Rust. حوّل واضغط وادمج الصور والفيديو والصوت والمستندات دون رفع أي شيء.",
    ),
    ("status.ready", "Ready", "Prêt", "جاهز"),
    ("status.working", "Working…", "En cours…", "جارٍ العمل…"),
    ("status.done", "Done", "Terminé", "تم"),
    ("status.failed", "Something went wrong", "Une erreur est survenue", "حدث خطأ ما"),
    (
        "status.no_files",
        "Add a file to this batch first.",
        "Ajoutez d'abord un fichier.",
        "أضف ملفًا إلى هذه الدفعة أولًا.",
    ),
    (
        "status.no_images",
        "This tool needs images.",
        "Cet outil nécessite des images.",
        "تحتاج هذه الأداة إلى صور.",
    ),
    (
        "status.no_video",
        "This tool needs video files.",
        "Cet outil nécessite des fichiers vidéo.",
        "تحتاج هذه الأداة إلى ملفات فيديو.",
    ),
    (
        "status.no_audio",
        "This tool needs audio files.",
        "Cet outil nécessite des fichiers audio.",
        "تحتاج هذه الأداة إلى ملفات صوتية.",
    ),
    (
        "status.no_pdfs",
        "This tool needs PDF documents.",
        "Cet outil nécessite des documents PDF.",
        "تحتاج هذه الأداة إلى مستندات PDF.",
    ),
    (
        "status.need_two",
        "Choose at least two files to merge.",
        "Choisissez au moins deux fichiers à fusionner.",
        "اختر ملفين على الأقل للدمج.",
    ),
    ("status.added", "Added to the batch", "Ajouté au lot", "تمت الإضافة إلى الدفعة"),
    ("status.cleared", "Batch cleared", "Lot effacé", "تم مسح الدفعة"),
    ("status.removed", "File removed", "Fichier retiré", "تمت إزالة الملف"),
    ("status.saved", "Saved to", "Enregistré dans", "تم الحفظ في"),
    (
        "status.filtered",
        "No matching files in this batch.",
        "Aucun fichier correspondant dans ce lot.",
        "لا توجد ملفات مطابقة في هذه الدفعة.",
    ),
    ("misc.remove", "Remove", "Retirer", "إزالة"),
    ("misc.files", "files", "fichiers", "ملفات"),
    ("misc.page", "page", "page", "صفحة"),
    ("misc.pages", "pages", "pages", "صفحات"),
    ("misc.local", "On this device", "Sur cet appareil", "على هذا الجهاز"),
    (
        "misc.ready_hint",
        "Files never leave your computer.",
        "Vos fichiers ne quittent jamais votre ordinateur.",
        "ملفاتك لا تغادر جهازك أبدًا.",
    ),
    ("print.title", "Print in one go.", "Imprimer d'un coup.", "اطبع كل شيء دفعة واحدة."),
    (
        "print.sub",
        "PowerPoint, PDFs, images, text and code — printed in order.",
        "PowerPoint, PDF, images, textes et code — imprimés dans l'ordre.",
        "عروض PowerPoint وملفات PDF والصور والنصوص والأكواد — بالترتيب.",
    ),
    ("print.queue", "Print queue", "File d'impression", "قائمة الطباعة"),
    (
        "print.order_hint",
        "Use the arrows to set the print order.",
        "Utilisez les flèches pour définir l'ordre d'impression.",
        "استخدم الأسهم لترتيب الطباعة.",
    ),
    ("print.empty_title", "Nothing to print yet", "Rien à imprimer pour l'instant", "لا شيء للطباعة بعد"),
    (
        "print.empty_sub",
        "Add PowerPoint, PDF, image, text or code files and Ktool prints them one after another.",
        "Ajoutez des fichiers PowerPoint, PDF, image, texte ou code et Ktool les imprime l'un après l'autre.",
        "أضف ملفات PowerPoint أو PDF أو صورًا أو نصوصًا أو أكوادًا وسيطبعها Ktool واحدًا تلو الآخر.",
    ),
    ("print.add_title", "Add files to print", "Ajouter des fichiers à imprimer", "أضف ملفات للطباعة"),
    ("print.working", "Printing", "Impression", "جارٍ الطباعة"),
    ("print.done", "Printed", "Imprimé", "تمت الطباعة"),
    ("print.failed", "Print failed", "Échec de l'impression", "فشلت الطباعة"),
    ("print.sent", "Sent to the printer", "Envoyé à l'imprimante", "أُرسل إلى الطابعة"),
    ("print.sent_to_printer", "Default printer", "Imprimante par défaut", "الطابعة الافتراضية"),
    (
        "print.unsupported",
        "These files can't be printed",
        "Ces fichiers ne peuvent pas être imprimés",
        "لا يمكن طباعة هذه الملفات",
    ),
    ("print.cleared", "Print queue cleared", "File d'impression vidée", "تم مسح قائمة الطباعة"),
    ("print.remove", "Remove from queue", "Retirer de la file", "إزالة من القائمة"),
    ("print.move_up", "Print earlier", "Imprimer plus tôt", "تقديم في الترتيب"),
    ("print.move_down", "Print later", "Imprimer plus tard", "تأخير في الترتيب"),
    ("print.kind.presentation", "PowerPoint", "PowerPoint", "عرض تقديمي"),
    ("print.kind.pdf", "PDF", "PDF", "PDF"),
    ("print.kind.image", "Image", "Image", "صورة"),
    ("print.kind.text", "Text & code", "Texte et code", "نص وكود"),
    (
        "print.note",
        "Prints in list order to the selected printer",
        "Impression dans l'ordre de la liste vers l'imprimante choisie",
        "الطباعة بترتيب القائمة على الطابعة المختارة",
    ),
    ("print.printer", "Printer", "Imprimante", "الطابعة"),
    (
        "print.printer_default",
        "System default",
        "Imprimante par défaut",
        "الطابعة الافتراضية",
    ),
    (
        "print.printer_loading",
        "Loading printers…",
        "Chargement des imprimantes…",
        "جارٍ تحميل الطابعات…",
    ),
    (
        "print.printer_none",
        "No printers found",
        "Aucune imprimante trouvée",
        "لم يتم العثور على طابعات",
    ),
    (
        "print.printer_failed",
        "Could not read the printer list",
        "Impossible de lire la liste des imprimantes",
        "تعذّرت قراءة قائمة الطابعات",
    ),
    (
        "print.printer_refresh",
        "Refresh list",
        "Actualiser la liste",
        "تحديث القائمة",
    ),
    (
        "notif.title",
        "Notifications",
        "Notifications",
        "الإشعارات",
    ),
    (
        "notif.sub",
        "Everything Ktool has reported, newest first.",
        "Tout ce que Ktool a signalé, du plus récent au plus ancien.",
        "كل ما أبلغك به Ktool، الأحدث أولًا.",
    ),
    (
        "notif.empty_title",
        "No notifications",
        "Aucune notification",
        "لا توجد إشعارات",
    ),
    (
        "notif.empty_sub",
        "Finished jobs, prints and errors will show up here.",
        "Les tâches terminées, les impressions et les erreurs apparaîtront ici.",
        "ستظهر هنا المهام المكتملة والطباعة والأخطاء.",
    ),
    (
        "notif.clear",
        "Clear all",
        "Tout effacer",
        "مسح الكل",
    ),
    (
        "notif.unread",
        "unread",
        "non lues",
        "غير مقروءة",
    ),
    (
        "action.compress_note",
        "Compression re-encodes pictures as JPEG using the quality above.",
        "La compression ré-encode les images en JPEG avec la qualité ci-dessus.",
        "الضغط يعيد ترميز الصور بصيغة JPEG وفق مستوى الجودة أعلاه.",
    ),
];

pub fn t(lang: Lang, key: &'static str) -> &'static str {
    for (k, en, fr, ar) in STRINGS {
        if *k == key {
            return match lang {
                Lang::En => en,
                Lang::Fr => fr,
                Lang::Ar => ar,
            };
        }
    }
    key
}

pub fn file_count(lang: Lang, n: usize) -> String {
    match lang {
        Lang::En => format!("{n} {}", plural(n, "file", "files")),
        Lang::Fr => format!("{n} fichier{}", if n == 1 { "" } else { "s" }),
        Lang::Ar => ar_files(n),
    }
}

/// Label of the primary button in the Print view.
pub fn print_cta(lang: Lang, n: usize) -> String {
    match lang {
        Lang::En => format!("Print {n} {}", plural(n, "file", "files")),
        Lang::Fr => format!("Imprimer {n} fichier{}", if n == 1 { "" } else { "s" }),
        Lang::Ar => match n {
            0 => "طباعة".to_owned(),
            1 => "طباعة ملف واحد".to_owned(),
            2 => "طباعة ملفين".to_owned(),
            3..=10 => format!("طباعة {n} ملفات"),
            _ => format!("طباعة {n} ملفًا"),
        },
    }
}

fn ar_files(n: usize) -> String {
    match n {
        1 => "ملف واحد".to_owned(),
        2 => "ملفان".to_owned(),
        3..=10 => format!("{n} ملفات"),
        _ => format!("{n} ملفًا"),
    }
}

fn ar_docs(n: usize) -> String {
    match n {
        1 => "مستند واحد".to_owned(),
        2 => "مستندان".to_owned(),
        3..=10 => format!("{n} مستندات"),
        _ => format!("{n} مستندًا"),
    }
}

fn plural(n: usize, one: &'static str, many: &'static str) -> &'static str {
    if n == 1 { one } else { many }
}

pub fn cta(lang: Lang, tab: Tab, op: Operation, n: usize) -> String {
    if op == Operation::Resize && tab == Tab::Video {
        return match lang {
            Lang::En => format!("Resize {n} {}", plural(n, "video", "videos")),
            Lang::Fr => format!(
                "Redimensionner {n} vidéo{}",
                if n == 1 { "" } else { "s" }
            ),
            Lang::Ar => format!("تغيير حجم {} فيديوهات", n),
        };
    }
    if op == Operation::Compress && tab == Tab::Documents {
        return match lang {
            Lang::En => format!("Compress {n} {}", plural(n, "PDF", "PDFs")),
            Lang::Fr => format!("Compresser {n} PDF"),
            Lang::Ar => format!("ضغط {}", ar_docs(n)),
        };
    }
    match lang {
        Lang::En => match op {
            Operation::Compress => format!("Compress {n} {}", plural(n, "image", "images")),
            Operation::Resize => format!("Resize {n} {}", plural(n, "image", "images")),
            Operation::ToPdf => format!("Make PDF from {n} {}", plural(n, "image", "images")),
            Operation::MergeMedia => format!("Merge {n} {}", plural(n, "file", "files")),
            Operation::ExtractAudio => format!("Extract audio from {n} {}", plural(n, "video", "videos")),
            Operation::MergePdf => format!("Merge {n} {}", plural(n, "PDF", "PDFs")),
            Operation::SplitPdf => format!("Split {n} {}", plural(n, "PDF", "PDFs")),
            Operation::ExtractText => format!("Extract from {n} {}", plural(n, "PDF", "PDFs")),
            Operation::Zip => format!("Zip {n} {}", plural(n, "file", "files")),
            Operation::PdfToImages => {
                format!("Export pages from {n} {}", plural(n, "PDF", "PDFs"))
            }
            Operation::RotatePdf => format!("Rotate {n} {}", plural(n, "PDF", "PDFs")),
            Operation::StripMetadata => format!("Clean {n} {}", plural(n, "file", "files")),
            Operation::Convert => format!("Convert {n} {}", plural(n, "file", "files")),
        },
        Lang::Fr => match op {
            Operation::Compress => format!("Compresser {n} image{}", if n == 1 { "" } else { "s" }),
            Operation::Resize => format!("Redimensionner {n} image{}", if n == 1 { "" } else { "s" }),
            Operation::ToPdf => format!("Créer un PDF avec {n} image{}", if n == 1 { "" } else { "s" }),
            Operation::MergeMedia => format!("Fusionner {n} fichier{}", if n == 1 { "" } else { "s" }),
            Operation::ExtractAudio => format!("Extraire l'audio de {n} vidéo{}", if n == 1 { "" } else { "s" }),
            Operation::MergePdf => format!("Fusionner {n} PDF"),
            Operation::SplitPdf => format!("Diviser {n} PDF"),
            Operation::ExtractText => format!("Extraire de {n} PDF"),
            Operation::Zip => format!("Archiver {n} fichier{}", if n == 1 { "" } else { "s" }),
            Operation::PdfToImages => format!("Exporter les pages de {n} PDF"),
            Operation::RotatePdf => format!("Pivoter {n} PDF"),
            Operation::StripMetadata => format!("Nettoyer {n} fichier{}", if n == 1 { "" } else { "s" }),
            Operation::Convert => format!("Convertir {n} fichier{}", if n == 1 { "" } else { "s" }),
        },
        Lang::Ar => match op {
            Operation::Compress => format!("ضغط {} صور", n),
            Operation::Resize => format!("تغيير حجم {} صور", n),
            Operation::ToPdf => format!("إنشاء PDF من {} صور", n),
            Operation::MergeMedia => format!("دمج {}", ar_files(n)),
            Operation::ExtractAudio => format!("استخراج الصوت من {} فيديوهات", n),
            Operation::MergePdf => format!("دمج {}", ar_docs(n)),
            Operation::SplitPdf => format!("تقسيم {}", ar_docs(n)),
            Operation::ExtractText => format!("استخراج من {}", ar_docs(n)),
            Operation::Zip => format!("ضغط {}", ar_files(n)),
            Operation::PdfToImages => format!("تصدير صفحات {} PDF", ar_docs(n)),
            Operation::RotatePdf => format!("تدوير {}", ar_docs(n)),
            Operation::StripMetadata => format!("تنظيف {}", ar_files(n)),
            Operation::Convert => format!("تحويل {}", ar_files(n)),
        },
    }
}

pub fn op_name(lang: Lang, op: Operation) -> &'static str {
    let key = match op {
        Operation::Convert => "action.convert",
        Operation::Compress => "action.compress",
        Operation::Resize => "action.resize",
        Operation::ToPdf => "action.topdf",
        Operation::MergeMedia => "action.merge_media",
        Operation::ExtractAudio => "action.extract_audio",
        Operation::MergePdf => "action.merge_pdf",
        Operation::SplitPdf => "action.split",
        Operation::ExtractText => "action.extract",
        Operation::Zip => "action.zip",
        Operation::PdfToImages => "action.pdf_images",
        Operation::RotatePdf => "action.rotate",
        Operation::StripMetadata => "action.strip_meta",
    };
    t(lang, key)
}
