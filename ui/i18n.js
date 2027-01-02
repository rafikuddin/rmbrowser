// The browser's own words in other languages: the toolbar, menus and main screens. Web pages are never touched: this only
// runs on the browser's pages and inside its own toolbar. An English text that is not listed stays English.
// One function expression, so that it can be put into a page or into the toolbar script.
function rmI18n() {
  'use strict';
  const CODES = ['bn', 'hi', 'ar', 'es', 'fr', 'pt', 'ru', 'zh'];
  // English|বাংলা|हिन्दी|العربية|Español|Français|Português|Русский|中文   ({} is any part, {#} is a number)
  const DATA = `
Ask Claude|Claude-কে জিজ্ঞেস করুন|Claude से पूछें|اسأل Claude|Preguntar a Claude|Demander à Claude|Perguntar ao Claude|Спросить Claude|问问 Claude
Summarise this page|এই পেজের সারাংশ|इस पेज का सारांश|تلخيص هذه الصفحة|Resumir esta página|Résumer cette page|Resumir esta página|Кратко о странице|总结此页面
Ask about this page|এই পেজ নিয়ে প্রশ্ন|इस पेज के बारे में पूछें|اسأل عن هذه الصفحة|Preguntar sobre esta página|Question sur cette page|Perguntar sobre a página|Вопрос о странице|询问此页面
Explain|বুঝিয়ে দিন|समझाएँ|اشرح|Explicar|Expliquer|Explicar|Объяснить|解释
Rewrite|নতুন করে লিখুন|दोबारा लिखें|أعد الصياغة|Reescribir|Reformuler|Reescrever|Переписать|改写
New chat|নতুন চ্যাট|नई चैट|محادثة جديدة|Nuevo chat|Nouvelle discussion|Novo chat|Новый чат|新对话
Copy|কপি|कॉपी करें|نسخ|Copiar|Copier|Copiar|Копировать|复制
Copy link to highlight|হাইলাইটের লিংক কপি করুন|हाइलाइट का लिंक कॉपी करें|نسخ رابط التمييز|Copiar enlace al texto destacado|Copier le lien vers le passage|Copiar link do destaque|Копировать ссылку на фрагмент|复制指向突出显示内容的链接
Ask Claude about|Claude-কে জিজ্ঞেস করুন:|Claude से पूछें:|اسأل Claude عن|Preguntar a Claude sobre|Demander à Claude à propos de|Perguntar ao Claude sobre|Спросить Claude о|问问 Claude：
Search Google for|Google-এ খুঁজুন:|Google पर खोजें:|ابحث في Google عن|Buscar en Google|Rechercher sur Google|Pesquisar no Google por|Искать в Google:|用 Google 搜索
Search Bing for|Bing-এ খুঁজুন:|Bing पर खोजें:|ابحث في Bing عن|Buscar en Bing|Rechercher sur Bing|Pesquisar no Bing por|Искать в Bing:|用 Bing 搜索
Search Ecosia for|Ecosia-তে খুঁজুন:|Ecosia पर खोजें:|ابحث في Ecosia عن|Buscar en Ecosia|Rechercher sur Ecosia|Pesquisar no Ecosia por|Искать в Ecosia:|用 Ecosia 搜索
Search DuckDuckGo for|DuckDuckGo-তে খুঁজুন:|DuckDuckGo पर खोजें:|ابحث في DuckDuckGo عن|Buscar en DuckDuckGo|Rechercher sur DuckDuckGo|Pesquisar no DuckDuckGo por|Искать в DuckDuckGo:|用 DuckDuckGo 搜索
Print…|প্রিন্ট…|प्रिंट करें…|طباعة…|Imprimir…|Imprimer…|Imprimir…|Печать…|打印…
Open in reading mode|রিডিং মোডে খুলুন|रीडिंग मोड में खोलें|فتح في وضع القراءة|Abrir en modo lectura|Ouvrir en mode lecture|Abrir no modo de leitura|Открыть в режиме чтения|在阅读模式中打开
Translate selection to|বাছাই করা লেখা অনুবাদ করুন:|चुना हुआ टेक्स्ट अनुवाद करें:|ترجمة التحديد إلى|Traducir la selección al|Traduire la sélection en|Traduzir seleção para|Перевести выделенное на|将所选内容翻译成
Save page|পেজ সেভ করুন|पेज सेव करें|حفظ الصفحة|Guardar página|Enregistrer la page|Salvar página|Сохранить страницу|保存网页
View page source|পেজের সোর্স দেখুন|पेज का सोर्स देखें|عرض مصدر الصفحة|Ver código fuente de la página|Afficher le code source de la page|Ver código-fonte da página|Просмотр кода страницы|查看网页源代码
Create QR code for this page|এই পেজের QR কোড বানান|इस पेज का QR कोड बनाएँ|إنشاء رمز QR لهذه الصفحة|Crear código QR de esta página|Créer un code QR pour cette page|Criar código QR desta página|Создать QR-код этой страницы|为此网页创建二维码
Scan QR code|QR কোড স্ক্যান করুন|QR कोड स्कैन करें|امسح رمز QR|Escanear código QR|Scanner le code QR|Ler código QR|Отсканируйте QR-код|扫描二维码
Copy link|লিংক কপি করুন|लिंक कॉपी करें|نسخ الرابط|Copiar enlace|Copier le lien|Copiar link|Копировать ссылку|复制链接
This address is too long for a QR code.|ঠিকানাটি QR কোডের জন্য খুব বড়।|यह पता QR कोड के लिए बहुत लंबा है।|هذا العنوان أطول من أن يتسع له رمز QR.|Esta dirección es demasiado larga para un código QR.|Cette adresse est trop longue pour un code QR.|Este endereço é longo demais para um código QR.|Адрес слишком длинный для QR-кода.|网址太长，无法生成二维码。
Line wrap|লাইন র‍্যাপ|लाइन रैप|التفاف السطر|Ajuste de línea|Retour à la ligne|Quebra de linha|Перенос строк|自动换行
My extensions|আমার এক্সটেনশন|मेरे एक्सटेंशन|إضافاتي|Mis extensiones|Mes extensions|Minhas extensões|Мои расширения|我的扩展程序
All extensions|সব এক্সটেনশন|सभी एक्सटेंशन|كل الإضافات|Todas las extensiones|Toutes les extensions|Todas as extensões|Все расширения|所有扩展程序
Paused sites|যেসব সাইটে বন্ধ|रोकी गई साइटें|المواقع المتوقفة|Sitios en pausa|Sites en pause|Sites pausados|Приостановленные сайты|已暂停的网站
Turn back on|আবার চালু করুন|फिर से चालू करें|إعادة التشغيل|Reactivar|Réactiver|Reativar|Включить снова|重新开启
Description|বিবরণ|विवरण|الوصف|Descripción|Description|Descrição|Описание|说明
What it does|যা করে|यह क्या करता है|ما الذي تفعله|Qué hace|Ce qu’elle fait|O que faz|Что делает|功能
Site access|সাইটে অ্যাক্সেস|साइट का ऐक्सेस|الوصول إلى المواقع|Acceso a sitios|Accès aux sites|Acesso a sites|Доступ к сайтам|网站访问权限
Inspect|পরিদর্শন|जाँचें|فحص|Inspeccionar|Inspecter|Inspecionar|Просмотреть код|检查
New tab|নতুন ট্যাব|नया टैब|علامة تبويب جديدة|Nueva pestaña|Nouvel onglet|Nova guia|Новая вкладка|新标签页
New Incognito tab|নতুন ইনকগনিটো ট্যাব|नया गुप्त टैब|علامة تبويب جديدة للتصفح المتخفي|Nueva pestaña de incógnito|Nouvel onglet de navigation privée|Nova guia anônima|Новая вкладка инкогнито|新的无痕标签页
New private tab|নতুন প্রাইভেট ট্যাব|नया निजी टैब|علامة تبويب خاصة جديدة|Nueva pestaña privada|Nouvel onglet privé|Nova guia privada|Новая приватная вкладка|新的隐私标签页
Home|হোম|होम|الصفحة الرئيسية|Inicio|Accueil|Início|Главная|主页
Back|পেছনে|पीछे|رجوع|Atrás|Retour|Voltar|Назад|后退
Forward|সামনে|आगे|تقدم|Adelante|Suivant|Avançar|Вперёд|前进
Reload|রিলোড|फिर से लोड करें|إعادة التحميل|Volver a cargar|Actualiser|Recarregar|Обновить|重新加载
Stop|থামান|रोकें|إيقاف|Detener|Arrêter|Parar|Остановить|停止
Stop loading|লোড করা থামান|लोड करना रोकें|إيقاف التحميل|Detener la carga|Arrêter le chargement|Parar de carregar|Остановить загрузку|停止加载
Menu|মেনু|मेन्यू|القائمة|Menú|Menu|Menu|Меню|菜单
Tabs|ট্যাব|टैब|علامات التبويب|Pestañas|Onglets|Guias|Вкладки|标签页
Close|বন্ধ করুন|बंद करें|إغلاق|Cerrar|Fermer|Fechar|Закрыть|关闭
New tab to the right|ডানে নতুন ট্যাব|दाईं ओर नया टैब|علامة تبويب جديدة على اليمين|Nueva pestaña a la derecha|Nouvel onglet à droite|Nova guia à direita|Новая вкладка справа|在右侧新建标签页
Duplicate|ডুপ্লিকেট করুন|डुप्लीकेट करें|تكرار|Duplicar|Dupliquer|Duplicar|Дублировать|复制标签页
Pin|পিন করুন|पिन करें|تثبيت|Fijar|Épingler|Fixar|Закрепить|固定
Unpin|আনপিন করুন|अनपिन करें|إلغاء التثبيت|Dejar de fijar|Détacher|Desafixar|Открепить|取消固定
Close other tabs|অন্য ট্যাবগুলো বন্ধ করুন|बाकी टैब बंद करें|إغلاق علامات التبويب الأخرى|Cerrar las demás pestañas|Fermer les autres onglets|Fechar as outras guias|Закрыть другие вкладки|关闭其他标签页
Close tabs to the right|ডানের ট্যাবগুলো বন্ধ করুন|दाईं ओर के टैब बंद करें|إغلاق علامات التبويب على اليمين|Cerrar las pestañas a la derecha|Fermer les onglets à droite|Fechar as guias à direita|Закрыть вкладки справа|关闭右侧标签页
Reopen closed tab|বন্ধ করা ট্যাব আবার খুলুন|बंद टैब फिर से खोलें|إعادة فتح علامة التبويب المغلقة|Volver a abrir la pestaña cerrada|Rouvrir l’onglet fermé|Reabrir guia fechada|Открыть закрытую вкладку|重新打开关闭的标签页
Close tab|ট্যাব বন্ধ করুন|टैब बंद करें|إغلاق علامة التبويب|Cerrar pestaña|Fermer l’onglet|Fechar guia|Закрыть вкладку|关闭标签页
Close all tabs|সব ট্যাব বন্ধ করুন|सभी टैब बंद करें|إغلاق كل علامات التبويب|Cerrar todas las pestañas|Fermer tous les onglets|Fechar todas as guias|Закрыть все вкладки|关闭所有标签页
Clear|মুছুন|साफ़ करें|مسح|Borrar|Effacer|Limpar|Очистить|清除
Cancel|বাতিল|रद्द करें|إلغاء|Cancelar|Annuler|Cancelar|Отмена|取消
Done|হয়ে গেছে|हो गया|تم|Listo|OK|Concluído|Готово|完成
Save|সেভ করুন|सेव करें|حفظ|Guardar|Enregistrer|Salvar|Сохранить|保存
Update|আপডেট|अपडेट करें|تحديث|Actualizar|Mettre à jour|Atualizar|Обновить|更新
PDF editor|পিডিএফ এডিটর|PDF संपादक|محرر PDF|Editor de PDF|Éditeur PDF|Editor de PDF|Редактор PDF|PDF 编辑器
Open PDF|পিডিএফ খুলুন|PDF खोलें|فتح PDF|Abrir PDF|Ouvrir un PDF|Abrir PDF|Открыть PDF|打开 PDF
Add PDF|পিডিএফ যোগ করুন|PDF जोड़ें|إضافة PDF|Añadir PDF|Ajouter un PDF|Adicionar PDF|Добавить PDF|添加 PDF
Select|বাছাই|चुनें|تحديد|Seleccionar|Sélectionner|Selecionar|Выбрать|选择
Text|লেখা|टेक्स्ट|نص|Texto|Texte|Texto|Текст|文字
Highlight|হাইলাইট|हाइलाइट|تمييز|Resaltar|Surligner|Destacar|Выделить|高亮
Draw|আঁকুন|चित्र बनाएँ|رسم|Dibujar|Dessiner|Desenhar|Рисовать|绘图
Cover|ঢেকে দিন|ढकें|تغطية|Cubrir|Masquer|Cobrir|Закрыть|遮盖
Sign|স্বাক্ষর|हस्ताक्षर|توقيع|Firmar|Signer|Assinar|Подпись|签名
Picture|ছবি|तस्वीर|صورة|Imagen|Image|Imagem|Картинка|图片
Color|রং|रंग|اللون|Color|Couleur|Cor|Цвет|颜色
Size|আকার|आकार|الحجم|Tamaño|Taille|Tamanho|Размер|大小
Undo|আগের অবস্থায় ফেরান|पूर्ववत करें|تراجع|Deshacer|Annuler l’action|Desfazer|Отменить действие|撤销
Zoom in|বড় করুন|ज़ूम इन|تكبير|Acercar|Zoom avant|Ampliar|Увеличить|放大
Zoom out|ছোট করুন|ज़ूम आउट|تصغير|Alejar|Zoom arrière|Reduzir|Уменьшить|缩小
Save copy|কপি সেভ করুন|कॉपी सहेजें|حفظ نسخة|Guardar copia|Enregistrer une copie|Salvar cópia|Сохранить копию|保存副本
Open a PDF to edit it|সম্পাদনা করতে একটি পিডিএফ খুলুন|संपादन के लिए कोई PDF खोलें|افتح ملف PDF لتحريره|Abre un PDF para editarlo|Ouvrez un PDF pour le modifier|Abra um PDF para editar|Откройте PDF для редактирования|打开 PDF 进行编辑
or drop it here|অথবা এখানে টেনে ছাড়ুন|या उसे यहाँ छोड़ें|أو أفلته هنا|o suéltalo aquí|ou déposez-le ici|ou solte-o aqui|или перетащите сюда|或拖放到此处
Your file stays on this computer.|আপনার ফাইল এই কম্পিউটারেই থাকে।|आपकी फ़ाइल इसी कंप्यूटर पर रहती है।|يبقى ملفك على هذا الحاسوب.|Tu archivo se queda en este ordenador.|Votre fichier reste sur cet ordinateur.|Seu arquivo fica neste computador.|Файл остаётся на этом компьютере.|文件只保留在这台电脑上。
Rotate page|পাতা ঘোরান|पेज घुमाएँ|تدوير الصفحة|Girar página|Faire pivoter la page|Girar página|Повернуть страницу|旋转页面
Move page up|পাতা ওপরে নিন|पेज ऊपर ले जाएँ|نقل الصفحة لأعلى|Subir página|Monter la page|Mover página para cima|Переместить страницу вверх|页面上移
Move page down|পাতা নিচে নিন|पेज नीचे ले जाएँ|نقل الصفحة لأسفل|Bajar página|Descendre la page|Mover página para baixo|Переместить страницу вниз|页面下移
Delete page|পাতা মুছুন|पेज हटाएँ|حذف الصفحة|Eliminar página|Supprimer la page|Excluir página|Удалить страницу|删除页面
Draw your signature|আপনার স্বাক্ষর আঁকুন|अपने हस्ताक्षर बनाएँ|ارسم توقيعك|Dibuja tu firma|Dessinez votre signature|Desenhe sua assinatura|Нарисуйте подпись|手写签名
Choose a picture instead|এর বদলে ছবি বেছে নিন|इसके बजाय तस्वीर चुनें|اختر صورة بدلاً من ذلك|Elegir una imagen|Choisir une image|Escolher uma imagem|Выбрать картинку|改用图片
Use|ব্যবহার করুন|इस्तेमाल करें|استخدام|Usar|Utiliser|Usar|Использовать|使用
Discard your changes?|পরিবর্তনগুলো বাদ দেবেন?|अपने बदलाव हटाएँ?|هل تريد تجاهل التغييرات؟|¿Descartar los cambios?|Abandonner vos modifications ?|Descartar as alterações?|Отменить изменения?|放弃更改？
Discard|বাদ দিন|हटाएँ|تجاهل|Descartar|Abandonner|Descartar|Не сохранять|放弃
Keep editing|সম্পাদনা চালিয়ে যান|संपादन जारी रखें|متابعة التحرير|Seguir editando|Continuer la modification|Continuar editando|Продолжить|继续编辑
Click the page to place it.|বসাতে পাতায় ক্লিক করুন।|रखने के लिए पेज पर क्लिक करें।|انقر على الصفحة لوضعه.|Haz clic en la página para colocarlo.|Cliquez sur la page pour le placer.|Clique na página para posicionar.|Щёлкните по странице, чтобы разместить.|点击页面放置。
Cover hides text but does not remove it from the file.|ঢেকে দিলে লেখা আড়াল হয়, কিন্তু ফাইল থেকে মুছে যায় না।|ढकने से टेक्स्ट छिपता है, फ़ाइल से हटता नहीं।|التغطية تخفي النص لكنها لا تحذفه من الملف.|Cubrir oculta el texto, pero no lo borra del archivo.|Masquer cache le texte sans le supprimer du fichier.|Cobrir esconde o texto, mas não o remove do arquivo.|Закрытый текст не виден, но остаётся в файле.|遮盖只隐藏文字，并不会从文件中删除。
This PDF is locked or damaged, so it cannot be edited here.|এই পিডিএফ লক করা বা নষ্ট, তাই এখানে সম্পাদনা করা যাবে না।|यह PDF लॉक या खराब है, इसलिए यहाँ संपादित नहीं हो सकती।|ملف PDF هذا مقفل أو تالف، لذا لا يمكن تحريره هنا.|Este PDF está bloqueado o dañado y no se puede editar aquí.|Ce PDF est verrouillé ou endommagé et ne peut pas être modifié ici.|Este PDF está bloqueado ou danificado e não pode ser editado aqui.|PDF заблокирован или повреждён, редактировать его здесь нельзя.|此 PDF 已加锁或损坏，无法在此编辑。
This picture could not be opened.|ছবিটি খোলা যায়নি।|यह तस्वीर नहीं खुल सकी।|تعذر فتح هذه الصورة.|No se pudo abrir esta imagen.|Impossible d’ouvrir cette image.|Não foi possível abrir esta imagem.|Не удалось открыть картинку.|无法打开此图片。
Opening…|খোলা হচ্ছে…|खुल रहा है…|جارٍ الفتح…|Abriendo…|Ouverture…|Abrindo…|Открытие…|正在打开…
Saving…|সেভ হচ্ছে…|सहेजा जा रहा है…|جارٍ الحفظ…|Guardando…|Enregistrement…|Salvando…|Сохранение…|正在保存…
Your copy goes to Downloads.|আপনার কপি ডাউনলোডসে যাচ্ছে।|आपकी कॉपी डाउनलोड में जाएगी।|ستُحفظ نسختك في التنزيلات.|La copia irá a Descargas.|Votre copie va dans Téléchargements.|Sua cópia vai para Downloads.|Копия сохраняется в «Загрузки».|副本将保存到“下载”。
The copy could not be saved.|কপিটি সেভ করা যায়নি।|कॉपी सहेजी नहीं जा सकी।|تعذر حفظ النسخة.|No se pudo guardar la copia.|Impossible d’enregistrer la copie.|Não foi possível salvar a cópia.|Не удалось сохранить копию.|无法保存副本。
Does not run on websites.|ওয়েবসাইটে চলে না।|वेबसाइटों पर नहीं चलता।|لا يعمل على المواقع.|No se ejecuta en sitios web.|Ne s’exécute pas sur les sites Web.|Não é executado em sites.|Не работает на сайтах.|不在网站上运行。
Open it from the main menu, or type about:pdf in the address bar. It works without the internet, and the file stays on this computer.|মূল মেনু থেকে খুলুন, অথবা অ্যাড্রেস বারে about:pdf লিখুন। ইন্টারনেট ছাড়াই চলে, ফাইল এই কম্পিউটারেই থাকে।|इसे मुख्य मेनू से खोलें, या पता बार में about:pdf लिखें। यह बिना इंटरनेट चलता है और फ़ाइल इसी कंप्यूटर पर रहती है।|افتحه من القائمة الرئيسية أو اكتب about:pdf في شريط العنوان. يعمل دون إنترنت ويبقى الملف على هذا الحاسوب.|Ábrelo desde el menú principal o escribe about:pdf en la barra de direcciones. Funciona sin internet y el archivo se queda en este ordenador.|Ouvrez-le depuis le menu principal ou tapez about:pdf dans la barre d’adresse. Il fonctionne sans Internet et le fichier reste sur cet ordinateur.|Abra pelo menu principal ou digite about:pdf na barra de endereços. Funciona sem internet e o arquivo fica neste computador.|Откройте из главного меню или введите about:pdf в адресной строке. Работает без интернета, файл остаётся на компьютере.|从主菜单打开，或在地址栏输入 about:pdf。无需联网，文件只保留在这台电脑上。
Cover paints over something. The words under it stay in the file, so do not use it to remove secrets.|ঢেকে দিন শুধু ওপরে রং করে। নিচের লেখা ফাইলে থেকে যায়, তাই গোপন তথ্য মুছতে এটি ব্যবহার করবেন না।|ढकें बस ऊपर रंग करता है। नीचे के शब्द फ़ाइल में रहते हैं, इसलिए गोपनीय बातें हटाने के लिए इसका उपयोग न करें।|التغطية تلوّن فوق المحتوى فقط، وتبقى الكلمات تحتها في الملف، فلا تستخدمها لحذف الأسرار.|Cubrir solo pinta encima. Las palabras siguen en el archivo, así que no lo uses para borrar secretos.|Masquer ne fait que peindre par-dessus. Les mots restent dans le fichier : ne l’utilisez pas pour effacer des secrets.|Cobrir apenas pinta por cima. As palavras continuam no arquivo, então não use para apagar segredos.|Инструмент лишь закрашивает сверху. Слова остаются в файле, поэтому не используйте его для удаления секретов.|遮盖只是在上面涂色，下面的文字仍在文件中，请勿用它删除机密内容。
PDFs locked with a password cannot be edited. Save your copy before closing the tab.|পাসওয়ার্ড দিয়ে লক করা পিডিএফ সম্পাদনা করা যায় না। ট্যাব বন্ধ করার আগে কপি সেভ করুন।|पासवर्ड से लॉक PDF संपादित नहीं हो सकती। टैब बंद करने से पहले कॉपी सहेजें।|لا يمكن تحرير ملفات PDF المقفلة بكلمة مرور. احفظ نسختك قبل إغلاق علامة التبويب.|Los PDF protegidos con contraseña no se pueden editar. Guarda la copia antes de cerrar la pestaña.|Les PDF protégés par mot de passe ne peuvent pas être modifiés. Enregistrez votre copie avant de fermer l’onglet.|PDFs protegidos por senha não podem ser editados. Salve a cópia antes de fechar a guia.|PDF с паролем редактировать нельзя. Сохраните копию до закрытия вкладки.|无法编辑受密码保护的 PDF。关闭标签页前请先保存副本。
Edit text|লেখা সম্পাদনা|टेक्स्ट बदलें|تعديل النص|Editar texto|Modifier le texte|Editar texto|Изменить текст|编辑文字
Click a line of text to change it. Clear the box to remove the line.|বদলাতে কোনো লেখার লাইনে ক্লিক করুন। লাইনটি মুছতে বাক্সটি খালি করুন।|बदलने के लिए टेक्स्ट की किसी पंक्ति पर क्लिक करें। पंक्ति हटाने के लिए बॉक्स खाली करें।|انقر على سطر من النص لتغييره. أفرغ المربع لحذف السطر.|Haz clic en una línea de texto para cambiarla. Vacía el cuadro para quitarla.|Cliquez sur une ligne de texte pour la modifier. Videz la zone pour la supprimer.|Clique numa linha de texto para alterá-la. Esvazie a caixa para removê-la.|Нажмите на строку текста, чтобы изменить её. Очистите поле, чтобы удалить строку.|点击一行文字即可修改。清空文本框可删除该行。
This page has no text that can be changed. It may be a scanned picture.|এই পৃষ্ঠায় বদলানোর মতো কোনো লেখা নেই। এটি স্ক্যান করা ছবি হতে পারে।|इस पेज पर बदलने लायक कोई टेक्स्ट नहीं है। यह स्कैन की गई तस्वीर हो सकती है।|لا يوجد نص قابل للتغيير في هذه الصفحة. قد تكون صورة ممسوحة ضوئيًا.|Esta página no tiene texto que se pueda cambiar. Puede ser una imagen escaneada.|Cette page n’a aucun texte modifiable. Il s’agit peut-être d’une image numérisée.|Esta página não tem texto que possa ser alterado. Pode ser uma imagem digitalizada.|На этой странице нет изменяемого текста. Возможно, это отсканированное изображение.|此页面没有可修改的文字，可能是扫描图片。
Saved.|সেভ হয়েছে।|सहेज लिया गया।|تم الحفظ.|Guardado.|Enregistré.|Salvo.|Сохранено.|已保存。
No changes to save.|সেভ করার মতো কোনো পরিবর্তন নেই।|सहेजने के लिए कोई बदलाव नहीं है।|لا توجد تغييرات لحفظها.|No hay cambios que guardar.|Aucune modification à enregistrer.|Nenhuma alteração para salvar.|Нет изменений для сохранения.|没有需要保存的更改。
The file was changed by another program. Use Save copy.|অন্য একটি প্রোগ্রাম ফাইলটি বদলেছে। Save copy ব্যবহার করুন।|किसी दूसरे प्रोग्राम ने फ़ाइल बदल दी है। Save copy इस्तेमाल करें।|غيّر برنامج آخر هذا الملف. استخدم «حفظ نسخة».|Otro programa cambió el archivo. Usa Guardar copia.|Un autre programme a modifié le fichier. Utilisez Enregistrer une copie.|Outro programa alterou o arquivo. Use Salvar cópia.|Файл изменён другой программой. Используйте «Сохранить копию».|文件已被其他程序更改。请使用“保存副本”。
The file could not be saved. Close it in other programs, or use Save copy.|ফাইলটি সেভ করা যায়নি। অন্য প্রোগ্রামে এটি বন্ধ করুন, অথবা Save copy ব্যবহার করুন।|फ़ाइल सहेजी नहीं जा सकी। इसे दूसरे प्रोग्राम में बंद करें, या Save copy इस्तेमाल करें।|تعذر حفظ الملف. أغلقه في البرامج الأخرى أو استخدم «حفظ نسخة».|No se pudo guardar el archivo. Ciérralo en otros programas o usa Guardar copia.|Impossible d’enregistrer le fichier. Fermez-le dans les autres programmes ou utilisez Enregistrer une copie.|Não foi possível salvar o arquivo. Feche-o em outros programas ou use Salvar cópia.|Не удалось сохранить файл. Закройте его в других программах или используйте «Сохранить копию».|无法保存文件。请在其他程序中关闭它，或使用“保存副本”。
Press Open PDF again.|Open PDF আবার চাপুন।|Open PDF फिर दबाएँ।|اضغط «فتح PDF» مرة أخرى.|Pulsa Abrir PDF otra vez.|Appuyez de nouveau sur Ouvrir un PDF.|Pressione Abrir PDF novamente.|Нажмите «Открыть PDF» ещё раз.|请再次点击“打开 PDF”。
This file could not be opened.|এই ফাইলটি খোলা যায়নি।|यह फ़ाइल खोली नहीं जा सकी।|تعذر فتح هذا الملف.|No se pudo abrir este archivo.|Impossible d’ouvrir ce fichier.|Não foi possível abrir este arquivo.|Не удалось открыть этот файл.|无法打开此文件。
Opens a PDF to change its text, add highlights, drawings, a signature or pictures, arrange its pages and save it.|PDF খুলে লেখা বদলানো, হাইলাইট, আঁকা, স্বাক্ষর বা ছবি যোগ করা, পৃষ্ঠা সাজানো ও সেভ করা যায়।|PDF खोलकर उसका टेक्स्ट बदलें, हाइलाइट, ड्रॉइंग, हस्ताक्षर या तस्वीरें जोड़ें, पेज क्रम में लगाएँ और सहेजें।|يفتح ملف PDF لتغيير نصه وإضافة تمييز ورسومات وتوقيع أو صور وترتيب صفحاته وحفظه.|Abre un PDF para cambiar su texto, añadir resaltados, dibujos, una firma o imágenes, ordenar sus páginas y guardarlo.|Ouvre un PDF pour modifier son texte, ajouter des surlignages, des dessins, une signature ou des images, organiser ses pages et l’enregistrer.|Abre um PDF para alterar o texto, adicionar destaques, desenhos, uma assinatura ou imagens, organizar as páginas e salvar.|Открывает PDF, чтобы менять текст, добавлять выделения, рисунки, подпись или изображения, менять порядок страниц и сохранять.|打开 PDF 以修改文字、添加高亮、绘图、签名或图片、整理页面并保存。
Edit text changes one line at a time, in a similar font. Lines do not re-flow, and a scanned page has no text to change.|Edit text একবারে একটি লাইন কাছাকাছি ফন্টে বদলায়। লাইন নিজে থেকে পুনর্বিন্যাস হয় না, আর স্ক্যান করা পৃষ্ঠায় বদলানোর মতো লেখা থাকে না।|Edit text एक बार में एक पंक्ति को मिलते-जुलते फ़ॉन्ट में बदलता है। पंक्तियाँ अपने-आप दोबारा नहीं जमतीं, और स्कैन पेज में बदलने लायक टेक्स्ट नहीं होता।|يغيّر «تعديل النص» سطرًا واحدًا في كل مرة بخط مشابه. لا يعاد ترتيب الأسطر، ولا يوجد نص قابل للتغيير في الصفحة الممسوحة ضوئيًا.|Editar texto cambia una línea cada vez, con una fuente parecida. Las líneas no se reajustan y una página escaneada no tiene texto que cambiar.|Modifier le texte change une ligne à la fois, dans une police proche. Les lignes ne se réorganisent pas et une page numérisée n’a pas de texte à modifier.|Editar texto altera uma linha de cada vez, numa fonte parecida. As linhas não se reajustam, e uma página digitalizada não tem texto para alterar.|«Изменить текст» меняет по одной строке похожим шрифтом. Строки не переносятся заново, а на отсканированной странице нет текста для изменения.|“编辑文字”每次修改一行，使用相近字体。文字不会自动重排，扫描页面没有可修改的文字。
If you open a PDF from your computer, Save writes to that file and the address bar shows where it is.|কম্পিউটার থেকে PDF খুললে Save সেই ফাইলেই লেখে এবং ঠিকানা বারে তার অবস্থান দেখায়।|कंप्यूटर से PDF खोलने पर Save उसी फ़ाइल में लिखता है और पता बार उसका स्थान दिखाता है।|إذا فتحت ملف PDF من جهازك، يكتب «حفظ» في الملف نفسه ويعرض شريط العنوان مكانه.|Si abres un PDF de tu equipo, Guardar escribe en ese archivo y la barra de direcciones muestra dónde está.|Si vous ouvrez un PDF de votre ordinateur, Enregistrer écrit dans ce fichier et la barre d’adresse indique son emplacement.|Se abrir um PDF do computador, Salvar grava nesse arquivo e a barra de endereços mostra onde ele está.|Если открыть PDF с компьютера, «Сохранить» записывает в этот файл, а адресная строка показывает, где он.|打开电脑中的 PDF 时，“保存”会写入该文件，地址栏显示其位置。
Eraser|ইরেজার|इरेज़र|الممحاة|Borrador|Gomme|Borracha|Ластик|橡皮擦
Font|ফন্ট|फ़ॉन्ट|الخط|Fuente|Police|Fonte|Шрифт|字体
Bold|বোল্ড|बोल्ड|غامق|Negrita|Gras|Negrito|Полужирный|粗体
Italic|ইটালিক|इटैलिक|مائل|Cursiva|Italique|Itálico|Курсив|斜体
Underline|আন্ডারলাইন|रेखांकन|تسطير|Subrayado|Souligné|Sublinhado|Подчёркнутый|下划线
Align left|বামে সারিবদ্ধ|बाएँ संरेखित करें|محاذاة لليسار|Alinear a la izquierda|Aligner à gauche|Alinhar à esquerda|По левому краю|左对齐
Align center|মাঝে সারিবদ্ধ|बीच में संरेखित करें|توسيط|Centrar|Centrer|Centralizar|По центру|居中对齐
Align right|ডানে সারিবদ্ধ|दाएँ संरेखित करें|محاذاة لليمين|Alinear a la derecha|Aligner à droite|Alinhar à direita|По правому краю|右对齐
Justify paragraph|অনুচ্ছেদ জাস্টিফাই|अनुच्छेद जस्टिफ़ाई करें|ضبط الفقرة|Justificar párrafo|Justifier le paragraphe|Justificar parágrafo|Выровнять абзац по ширине|段落两端对齐
Click something you added to remove it, or drag on the page to rub out. The page’s own content is hidden, not removed from the file.|আপনার যোগ করা কিছু সরাতে তাতে ক্লিক করুন, অথবা মুছতে পৃষ্ঠার ওপর টেনে নিন। পৃষ্ঠার নিজস্ব লেখা বা ছবি ঢেকে যায়, ফাইল থেকে সরানো হয় না।|अपनी जोड़ी हुई चीज़ हटाने के लिए उस पर क्लिक करें, या मिटाने के लिए पेज पर खींचें। पेज की अपनी सामग्री छिपती है, फ़ाइल से हटती नहीं।|انقر على شيء أضفته لإزالته، أو اسحب على الصفحة للمسح. محتوى الصفحة الأصلي يُخفى ولا يُحذف من الملف.|Haz clic en algo que añadiste para quitarlo, o arrastra sobre la página para borrar. El contenido propio de la página se oculta, no se elimina del archivo.|Cliquez sur un élément ajouté pour le retirer, ou faites glisser sur la page pour gommer. Le contenu d’origine est masqué, pas supprimé du fichier.|Clique em algo que você adicionou para removê-lo, ou arraste sobre a página para apagar. O conteúdo da própria página fica oculto, não é removido do arquivo.|Нажмите на добавленный элемент, чтобы удалить его, или проведите по странице, чтобы стереть. Содержимое самой страницы скрывается, но не удаляется из файла.|点击您添加的内容即可删除，或在页面上拖动进行擦除。页面原有内容只是被遮盖，并未从文件中删除。
Safety check|নিরাপত্তা পরীক্ষা|सुरक्षा जाँच|فحص الأمان|Comprobación de seguridad|Contrôle de sécurité|Verificação de segurança|Проверка безопасности|安全检查
Updates, passwords and protection|আপডেট, পাসওয়ার্ড ও সুরক্ষা|अपडेट, पासवर्ड और बचाव|التحديثات وكلمات المرور والحماية|Actualizaciones, contraseñas y protección|Mises à jour, mots de passe et protection|Atualizações, senhas e proteção|Обновления, пароли и защита|更新、密码与防护
RM Browser is not the default|RM Browser ডিফল্ট নয়|RM Browser डिफ़ॉल्ट नहीं है|RM Browser ليس المتصفح الافتراضي|RM Browser no es el predeterminado|RM Browser n’est pas le navigateur par défaut|RM Browser não é o padrão|RM Browser не используется по умолчанию|RM Browser 不是默认浏览器
Change it in your phone’s settings|ফোনের সেটিংসে বদলান|फ़ोन की सेटिंग में बदलें|غيّره في إعدادات الهاتف|Cambiarlo en los ajustes del teléfono|Le modifier dans les paramètres du téléphone|Alterar nas configurações do telefone|Изменить в настройках телефона|在手机设置中更改
Choose it in your phone’s settings|ফোনের সেটিংসে বেছে নিন|फ़ोन की सेटिंग में चुनें|اختره في إعدادات الهاتف|Elegirlo en los ajustes del teléfono|Le choisir dans les paramètres du téléphone|Escolher nas configurações do telefone|Выбрать в настройках телефона|在手机设置中选择
Updates|আপডেট|अपडेट|التحديثات|Actualizaciones|Mises à jour|Atualizações|Обновления|更新
View|দেখুন|देखें|عرض|Ver|Afficher|Ver|Показать|查看
Review|পর্যালোচনা|समीक्षा करें|مراجعة|Revisar|Vérifier|Revisar|Проверить|检查
Turn on|চালু করুন|चालू करें|تشغيل|Activar|Activer|Ativar|Включить|开启
Check now|এখন পরীক্ষা করুন|अभी जाँचें|افحص الآن|Comprobar ahora|Vérifier maintenant|Verificar agora|Проверить сейчас|立即检查
Not checked yet.|এখনও পরীক্ষা করা হয়নি।|अभी तक जाँच नहीं हुई।|لم يتم الفحص بعد.|Aún no se ha comprobado.|Pas encore vérifié.|Ainda não verificado.|Ещё не проверялось.|尚未检查。
A new version is being downloaded.|নতুন সংস্করণ ডাউনলোড হচ্ছে।|नया वर्शन डाउनलोड हो रहा है।|يجري تنزيل إصدار جديد.|Se está descargando una versión nueva.|Une nouvelle version est en cours de téléchargement.|Uma nova versão está sendo baixada.|Загружается новая версия.|正在下载新版本。
A new version cannot be installed over this app.|এই অ্যাপের ওপর নতুন সংস্করণ ইনস্টল করা যাচ্ছে না।|इस ऐप के ऊपर नया वर्शन इंस्टॉल नहीं हो सकता।|لا يمكن تثبيت الإصدار الجديد فوق هذا التطبيق.|La versión nueva no se puede instalar sobre esta aplicación.|La nouvelle version ne peut pas être installée sur cette application.|A nova versão não pode ser instalada sobre este app.|Новую версию нельзя установить поверх этого приложения.|无法在此应用上安装新版本。
No weak or reused passwords|কোনো দুর্বল বা পুনর্ব্যবহৃত পাসওয়ার্ড নেই|कोई कमज़ोर या दोहराया गया पासवर्ड नहीं|لا توجد كلمات مرور ضعيفة أو مكررة|No hay contraseñas débiles ni repetidas|Aucun mot de passe faible ou réutilisé|Nenhuma senha fraca ou repetida|Слабых и повторяющихся паролей нет|没有弱密码或重复使用的密码
{#} weak, {#} reused|{#}টি দুর্বল, {#}টি পুনর্ব্যবহৃত|{#} कमज़ोर, {#} दोहराए गए|ضعيفة: {#}، مكررة: {#}|Débiles: {#}, repetidas: {#}|Faibles : {#}, réutilisés : {#}|Fracas: {#}, repetidas: {#}|Слабых: {#}, повторяющихся: {#}|弱密码 {#} 个，重复使用 {#} 个
Passwords to change|যেসব পাসওয়ার্ড বদলানো দরকার|बदलने लायक पासवर्ड|كلمات مرور يلزم تغييرها|Contraseñas que conviene cambiar|Mots de passe à changer|Senhas para trocar|Пароли, которые стоит сменить|需要更改的密码
Easy to guess, and used more than once|সহজে অনুমান করা যায়, এবং একাধিকবার ব্যবহৃত|आसानी से अनुमान लगने वाला, और एक से ज़्यादा बार इस्तेमाल|يسهل تخمينها ومستخدمة أكثر من مرة|Fácil de adivinar y usada más de una vez|Facile à deviner et utilisé plusieurs fois|Fácil de adivinhar e usada mais de uma vez|Легко угадать и используется не раз|容易猜到，且重复使用
Easy to guess|সহজে অনুমান করা যায়|आसानी से अनुमान लगने वाला|يسهل تخمينها|Fácil de adivinar|Facile à deviner|Fácil de adivinhar|Легко угадать|容易猜到
Used more than once|একাধিকবার ব্যবহৃত|एक से ज़्यादा बार इस्तेमाल|مستخدمة أكثر من مرة|Usada más de una vez|Utilisé plusieurs fois|Usada mais de uma vez|Используется не раз|重复使用
Secure connections|নিরাপদ সংযোগ|सुरक्षित कनेक्शन|الاتصالات الآمنة|Conexiones seguras|Connexions sécurisées|Conexões seguras|Защищённые соединения|安全连接
Addresses you type open with HTTPS.|আপনার টাইপ করা ঠিকানা HTTPS দিয়ে খোলে।|टाइप किए गए पते HTTPS से खुलते हैं।|تفتح العناوين التي تكتبها عبر HTTPS.|Las direcciones que escribes se abren con HTTPS.|Les adresses saisies s’ouvrent en HTTPS.|Os endereços digitados abrem com HTTPS.|Введённые адреса открываются по HTTPS.|您输入的网址以 HTTPS 打开。
Typed addresses may open without encryption.|টাইপ করা ঠিকানা এনক্রিপশন ছাড়া খুলতে পারে।|टाइप किए गए पते बिना एन्क्रिप्शन के खुल सकते हैं।|قد تفتح العناوين المكتوبة دون تشفير.|Las direcciones escritas pueden abrirse sin cifrado.|Les adresses saisies peuvent s’ouvrir sans chiffrement.|Os endereços digitados podem abrir sem criptografia.|Введённые адреса могут открываться без шифрования.|输入的网址可能以未加密方式打开。
Ad, tracker and pop-up blocking|বিজ্ঞাপন, ট্র্যাকার ও পপ-আপ ব্লক|विज्ञापन, ट्रैकर और पॉप-अप रोकना|حظر الإعلانات وأدوات التتبع والنوافذ المنبثقة|Bloqueo de anuncios, rastreadores y ventanas emergentes|Blocage des publicités, traceurs et fenêtres pop-up|Bloqueio de anúncios, rastreadores e pop-ups|Блокировка рекламы, трекеров и всплывающих окон|拦截广告、跟踪器和弹出窗口
Not everything is blocked.|সবকিছু ব্লক করা নেই।|सब कुछ रोका नहीं गया है।|لا يتم حظر كل شيء.|No se bloquea todo.|Tout n’est pas bloqué.|Nem tudo está bloqueado.|Блокируется не всё.|并未全部拦截。
Site permissions|সাইটের অনুমতি|साइट अनुमतियाँ|أذونات المواقع|Permisos de sitios|Autorisations des sites|Permissões de sites|Разрешения сайтов|网站权限
Sites allowed to use location, camera or microphone: {#}|অবস্থান, ক্যামেরা বা মাইক্রোফোন ব্যবহারের অনুমতি পাওয়া সাইট: {#}|स्थान, कैमरा या माइक्रोफ़ोन की अनुमति वाली साइटें: {#}|المواقع المسموح لها بالموقع أو الكاميرا أو الميكروفون: {#}|Sitios con permiso de ubicación, cámara o micrófono: {#}|Sites autorisés à utiliser la position, la caméra ou le micro : {#}|Sites com acesso a localização, câmera ou microfone: {#}|Сайтов с доступом к местоположению, камере или микрофону: {#}|可使用位置、摄像头或麦克风的网站：{#}
No site can use your location, camera or microphone.|কোনো সাইট আপনার অবস্থান, ক্যামেরা বা মাইক্রোফোন ব্যবহার করতে পারে না।|कोई साइट आपका स्थान, कैमरा या माइक्रोफ़ोन इस्तेमाल नहीं कर सकती।|لا يمكن لأي موقع استخدام موقعك أو الكاميرا أو الميكروفون.|Ningún sitio puede usar tu ubicación, cámara o micrófono.|Aucun site ne peut utiliser votre position, caméra ou micro.|Nenhum site pode usar sua localização, câmera ou microfone.|Ни один сайт не может использовать ваше местоположение, камеру или микрофон.|没有网站可以使用您的位置、摄像头或麦克风。
Passwords are looked at on this phone and sent nowhere. They are not compared with lists of leaked passwords.|পাসওয়ার্ড এই ফোনেই যাচাই করা হয়, কোথাও পাঠানো হয় না। ফাঁস হওয়া পাসওয়ার্ডের তালিকার সাথে মেলানো হয় না।|पासवर्ड इसी फ़ोन पर जाँचे जाते हैं और कहीं भेजे नहीं जाते। उन्हें लीक हुए पासवर्ड की सूचियों से नहीं मिलाया जाता।|تُفحص كلمات المرور على هذا الهاتف ولا تُرسل إلى أي مكان، ولا تُقارن بقوائم كلمات المرور المسرّبة.|Las contraseñas se revisan en este teléfono y no se envían a ningún sitio. No se comparan con listas de contraseñas filtradas.|Les mots de passe sont examinés sur ce téléphone et ne sont envoyés nulle part. Ils ne sont pas comparés à des listes de mots de passe divulgués.|As senhas são analisadas neste telefone e não são enviadas a lugar nenhum. Elas não são comparadas com listas de senhas vazadas.|Пароли проверяются на этом телефоне и никуда не отправляются. Со списками утёкших паролей они не сверяются.|密码仅在本机检查，不会发送到任何地方，也不会与泄露密码列表比对。
Incognito|ছদ্মবেশী|गुप्त|التصفح المتخفي|Incógnito|Navigation privée|Anônima|Инкогнито|无痕模式
Site controls|সাইট কন্ট্রোল|साइट कंट्रोल|عناصر التحكم في الموقع|Controles del sitio|Commandes du site|Controles do site|Управление сайтом|网站控制
Last visited today|শেষ ভিজিট আজ|आखिरी बार आज देखा गया|آخر زيارة اليوم|Última visita: hoy|Dernière visite aujourd’hui|Última visita hoje|Последнее посещение сегодня|上次访问时间：今天
Last visited yesterday|শেষ ভিজিট গতকাল|आखिरी बार कल देखा गया|آخر زيارة أمس|Última visita: ayer|Dernière visite hier|Última visita ontem|Последнее посещение вчера|上次访问时间：昨天
Last visited {#} days ago|শেষ ভিজিট {#} দিন আগে|आखिरी बार {#} दिन पहले देखा गया|آخر زيارة قبل {#} يوم|Última visita hace {#} días|Dernière visite il y a {#} jours|Última visita há {#} dias|Последнее посещение {#} дн. назад|上次访问时间：{#} 天前
About this page|এই পেজ সম্পর্কে|इस पेज के बारे में|حول هذه الصفحة|Acerca de esta página|À propos de cette page|Sobre esta página|Об этой странице|关于此网页
Search for its source and topic|এর উৎস ও বিষয় সম্পর্কে খুঁজুন|इसके स्रोत और विषय के बारे में खोजें|ابحث عن مصدرها وموضوعها|Busca su fuente y tema|Rechercher sa source et son sujet|Pesquise a fonte e o assunto|Поиск об источнике и теме|搜索其来源和主题
Cookies on this site: {#}|এই সাইটে কুকি: {#}|इस साइट पर कुकी: {#}|ملفات تعريف الارتباط في هذا الموقع: {#}|Cookies en este sitio: {#}|Cookies sur ce site : {#}|Cookies neste site: {#}|Файлы cookie на этом сайте: {#}|此网站上的 Cookie：{#}
This signs you out of the site and removes what it saved on this phone.|এতে আপনি সাইট থেকে সাইন আউট হবেন এবং এই ফোনে সাইটটি যা সেভ করেছে তা মুছে যাবে।|इससे आप साइट से साइन आउट हो जाएंगे और इस फ़ोन पर उसका सहेजा डेटा हट जाएगा।|سيؤدي هذا إلى تسجيل خروجك من الموقع وإزالة ما حفظه على هذا الهاتف.|Se cerrará tu sesión en el sitio y se borrará lo que guardó en este teléfono.|Vous serez déconnecté du site et ce qu’il a enregistré sur ce téléphone sera supprimé.|Isso desconecta você do site e remove o que ele salvou neste celular.|Вы выйдете из аккаунта на сайте, а сохранённое им на этом телефоне будет удалено.|这会让您退出该网站，并删除它保存在本手机上的内容。
Accessibility|অ্যাক্সেসিবিলিটি|सुलभता|إمكانية الوصول|Accesibilidad|Accessibilité|Acessibilidade|Специальные возможности|无障碍
Default zoom|ডিফল্ট জুম|डिफ़ॉल्ट ज़ूम|التكبير الافتراضي|Zoom predeterminado|Zoom par défaut|Zoom padrão|Масштаб по умолчанию|默认缩放
Make text and images larger or smaller for all sites you visit|সব সাইটে লেখা ও ছবি বড় বা ছোট করুন|सभी साइटों पर टेक्स्ट और इमेज बड़ी या छोटी करें|كبّر أو صغّر النص والصور في كل المواقع|Amplía o reduce texto e imágenes en todos los sitios|Agrandir ou réduire le texte et les images sur tous les sites|Aumente ou reduza texto e imagens em todos os sites|Увеличивать или уменьшать текст и картинки на всех сайтах|放大或缩小您访问的所有网站上的文字和图片
Preview|প্রিভিউ|पूर्वावलोकन|معاينة|Vista previa|Aperçu|Prévia|Предпросмотр|预览
The morning market|সকালের বাজার|सुबह का बाज़ार|سوق الصباح|El mercado de la mañana|Le marché du matin|A feira da manhã|Утренний рынок|早市
A short story to show the text size|লেখার আকার দেখাতে একটি ছোট গল্প|टेक्स्ट साइज़ दिखाने के लिए एक छोटी कहानी|قصة قصيرة لعرض حجم النص|Un relato corto para ver el tamaño del texto|Une courte histoire pour voir la taille du texte|Uma pequena história para mostrar o tamanho do texto|Короткий рассказ, чтобы увидеть размер текста|用来展示文字大小的小故事
The stalls opened as the sun came up, and the smell of fresh bread drifted down the narrow street.|সূর্য ওঠার সঙ্গে সঙ্গে দোকান খুলল, আর সরু গলিতে ভেসে এল টাটকা রুটির গন্ধ।|सूरज निकलते ही दुकानें खुलीं और ताज़ी रोटी की महक तंग गली में फैल गई।|فتحت الأكشاك مع شروق الشمس، وانتشرت رائحة الخبز الطازج في الزقاق الضيق.|Los puestos abrieron al salir el sol y el olor a pan recién hecho recorrió la calle estrecha.|Les étals ouvrirent au lever du soleil et l’odeur du pain frais descendit la ruelle.|As barracas abriram com o sol, e o cheiro de pão fresco desceu pela rua estreita.|Лавки открылись с восходом солнца, и по узкой улочке поплыл запах свежего хлеба.|太阳升起时摊位开张了，新鲜面包的香味飘过窄巷。
Saved zoom for sites|সাইটের সেভ করা জুম|साइटों का सहेजा ज़ूम|التكبير المحفوظ للمواقع|Zoom guardado de los sitios|Zoom enregistré pour les sites|Zoom salvo dos sites|Сохранённый масштаб сайтов|已保存的网站缩放
No site has its own zoom yet. Switch on the zoom option in the main menu to set one.|কোনো সাইটের আলাদা জুম নেই। সেট করতে মেনুতে জুম অপশন চালু করুন।|अभी किसी साइट का अलग ज़ूम नहीं है। सेट करने के लिए मेन्यू में ज़ूम विकल्प चालू करें।|لا يوجد موقع بتكبير خاص بعد. فعّل خيار التكبير في القائمة الرئيسية لتعيينه.|Ningún sitio tiene zoom propio todavía. Activa la opción de zoom en el menú principal.|Aucun site n’a encore son propre zoom. Activez l’option de zoom dans le menu principal.|Nenhum site tem zoom próprio ainda. Ative a opção de zoom no menu principal.|Пока ни у одного сайта нет своего масштаба. Включите пункт масштаба в главном меню.|还没有网站单独设置缩放。请在主菜单中开启缩放选项。
Show zoom option in main menu|প্রধান মেনুতে জুম অপশন দেখান|मुख्य मेन्यू में ज़ूम विकल्प दिखाएं|إظهار خيار التكبير في القائمة الرئيسية|Mostrar la opción de zoom en el menú principal|Afficher l’option de zoom dans le menu principal|Mostrar a opção de zoom no menu principal|Показывать масштаб в главном меню|在主菜单中显示缩放选项
Make it easier to customize zoom for different sites|বিভিন্ন সাইটের জুম সহজে বদলান|अलग-अलग साइटों का ज़ूम आसानी से बदलें|تسهيل تخصيص التكبير لكل موقع|Facilita ajustar el zoom de cada sitio|Réglez plus facilement le zoom de chaque site|Facilita ajustar o zoom de cada site|Проще настраивать масштаб для разных сайтов|更方便地为不同网站调整缩放
Force enable zoom|জোর করে জুম চালু করুন|ज़ूम ज़बरदस्ती चालू करें|فرض تفعيل التكبير|Forzar el zoom|Forcer l’activation du zoom|Forçar o zoom|Принудительно разрешить масштабирование|强制启用缩放
Override a website’s request to prevent zooming in|জুম বন্ধ রাখার ওয়েবসাইটের অনুরোধ উপেক্ষা করুন|ज़ूम रोकने के वेबसाइट के अनुरोध को न मानें|تجاهل طلب الموقع بمنع التكبير|Ignora la petición del sitio de impedir el zoom|Ignorer la demande du site d’empêcher le zoom|Ignora o pedido do site para impedir o zoom|Игнорировать запрет сайта на увеличение|忽略网站禁止缩放的要求
Simplified view for web pages|ওয়েব পেজের সরল ভিউ|वेब पेजों का सरल व्यू|العرض المبسط لصفحات الويب|Vista simplificada de páginas web|Affichage simplifié des pages web|Visualização simplificada de páginas|Упрощённый вид страниц|网页简化视图
Get notified when an article can be shown in simplified view|কোনো লেখা সরল ভিউতে দেখানো গেলে জানান|कोई लेख सरल व्यू में दिख सके तो बताएं|تنبيه عندما يمكن عرض مقال بشكل مبسط|Avisar cuando un artículo pueda verse simplificado|Être averti quand un article peut s’afficher en version simplifiée|Avisar quando um artigo puder ser simplificado|Сообщать, когда статью можно показать в упрощённом виде|当文章可用简化视图显示时通知我
This page has a simplified view|এই পেজের সরল ভিউ আছে|इस पेज का सरल व्यू उपलब्ध है|لهذه الصفحة عرض مبسط|Esta página tiene vista simplificada|Cette page a un affichage simplifié|Esta página tem visualização simplificada|У этой страницы есть упрощённый вид|此网页有简化视图
Zoom|জুম|ज़ूम|تكبير|Zoom|Zoom|Zoom|Масштаб|缩放
Zoom {#}%, simplified view|জুম {#}%, সরল ভিউ|ज़ूम {#}%, सरल व्यू|التكبير {#}%، العرض المبسط|Zoom {#} %, vista simplificada|Zoom {#} %, affichage simplifié|Zoom {#}%, visualização simplificada|Масштаб {#}%, упрощённый вид|缩放 {#}%，简化视图
Theme: {}|থিম: {}|थीम: {}|المظهر: {}|Tema: {}|Thème : {}|Tema: {}|Тема: {}|主题：{}
Edit picture|ছবি সম্পাদনা|तस्वीर बदलें|تعديل الصورة|Editar imagen|Modifier l’image|Editar imagem|Изменить картинку|编辑图片
Turn left|বামে ঘোরান|बाएँ घुमाएँ|تدوير لليسار|Girar a la izquierda|Pivoter à gauche|Girar para a esquerda|Повернуть влево|向左旋转
Turn right|ডানে ঘোরান|दाएँ घुमाएँ|تدوير لليمين|Girar a la derecha|Pivoter à droite|Girar para a direita|Повернуть вправо|向右旋转
Flip sideways|পাশাপাশি উল্টান|आड़ा पलटें|قلب أفقي|Voltear en horizontal|Retourner horizontalement|Inverter na horizontal|Отразить по горизонтали|水平翻转
Flip upside down|উপর-নিচ উল্টান|खड़ा पलटें|قلب رأسي|Voltear en vertical|Retourner verticalement|Inverter na vertical|Отразить по вертикали|垂直翻转
Crop|ক্রপ|क्रॉप|قص|Recortar|Rogner|Cortar|Обрезать|裁剪
Replace picture|ছবি বদলান|तस्वीर बदलकर दूसरी लगाएँ|استبدال الصورة|Reemplazar imagen|Remplacer l’image|Substituir imagem|Заменить картинку|替换图片
Click a picture to move, resize, turn, cut or delete it.|সরাতে, আকার বদলাতে, ঘোরাতে, কাটতে বা মুছতে একটি ছবিতে ক্লিক করুন।|खिसकाने, आकार बदलने, घुमाने, काटने या हटाने के लिए किसी तस्वीर पर क्लिक करें।|انقر على صورة لنقلها أو تغيير حجمها أو تدويرها أو قصها أو حذفها.|Haz clic en una imagen para moverla, cambiar su tamaño, girarla, recortarla o eliminarla.|Cliquez sur une image pour la déplacer, la redimensionner, la faire pivoter, la rogner ou la supprimer.|Clique em uma imagem para mover, redimensionar, girar, cortar ou excluir.|Нажмите на картинку, чтобы переместить, изменить размер, повернуть, обрезать или удалить её.|点击图片即可移动、缩放、旋转、裁剪或删除。
This page has no picture that can be changed.|এই পৃষ্ঠায় বদলানোর মতো কোনো ছবি নেই।|इस पेज पर बदलने लायक कोई तस्वीर नहीं है।|لا توجد في هذه الصفحة صورة يمكن تغييرها.|Esta página no tiene ninguna imagen que se pueda cambiar.|Cette page ne contient aucune image modifiable.|Esta página não tem nenhuma imagem que possa ser alterada.|На этой странице нет картинки, которую можно изменить.|本页没有可以修改的图片。
Drag over the part of the picture to keep.|ছবির যে অংশটি রাখবেন তার ওপর টেনে নিন।|तस्वीर का जो हिस्सा रखना है उस पर खींचें।|اسحب فوق الجزء الذي تريد الاحتفاظ به من الصورة.|Arrastra sobre la parte de la imagen que quieres conservar.|Faites glisser sur la partie de l’image à conserver.|Arraste sobre a parte da imagem que deseja manter.|Выделите часть картинки, которую нужно оставить.|在图片上拖动，框出要保留的部分。
Something old could not be removed, so it was covered.|পুরোনো কিছু সরানো যায়নি, তাই ঢেকে দেওয়া হয়েছে।|कोई पुरानी चीज़ हटाई नहीं जा सकी, इसलिए उसे ढक दिया गया।|تعذّرت إزالة شيء قديم، لذا تمت تغطيته.|No se pudo quitar algo antiguo, así que se ha cubierto.|Un élément ancien n’a pas pu être retiré, il a donc été masqué.|Não foi possível remover algo antigo, por isso foi coberto.|Не удалось удалить старый элемент, поэтому он закрыт.|有旧内容无法删除，已将其遮盖。
Delete|ডিলিট|मिटाएँ|حذف|Eliminar|Supprimer|Excluir|Удалить|删除
Remove|সরান|हटाएँ|إزالة|Quitar|Retirer|Remover|Убрать|移除
Add|যোগ করুন|जोड़ें|إضافة|Añadir|Ajouter|Adicionar|Добавить|添加
Open|খুলুন|खोलें|فتح|Abrir|Ouvrir|Abrir|Открыть|打开
Search|খুঁজুন|खोजें|بحث|Buscar|Rechercher|Pesquisar|Поиск|搜索
Settings|সেটিংস|सेटिंग|الإعدادات|Configuración|Paramètres|Configurações|Настройки|设置
History|ইতিহাস|इतिहास|السجل|Historial|Historique|Histórico|История|历史记录
Bookmarks|বুকমার্ক|बुकमार्क|الإشارات المرجعية|Marcadores|Favoris|Favoritos|Закладки|书签
Downloads|ডাউনলোড|डाउनलोड|التنزيلات|Descargas|Téléchargements|Downloads|Загрузки|下载内容
Passwords|পাসওয়ার্ড|पासवर्ड|كلمات المرور|Contraseñas|Mots de passe|Senhas|Пароли|密码
Addresses|ঠিকানা|पते|العناوين|Direcciones|Adresses|Endereços|Адреса|地址
Extensions|এক্সটেনশন|एक्सटेंशन|الإضافات|Extensiones|Extensions|Extensões|Расширения|扩展程序
Help and About|সাহায্য ও পরিচিতি|सहायता और परिचय|المساعدة وحول التطبيق|Ayuda e información|Aide et à propos|Ajuda e sobre|Справка и сведения|帮助与关于
Make RM Browser default|RM Browser-কে ডিফল্ট করুন|RM Browser को डिफ़ॉल्ट बनाएँ|اجعل RM Browser المتصفح الافتراضي|Usar RM Browser por defecto|Définir RM Browser par défaut|Tornar o RM Browser padrão|Сделать RM Browser по умолчанию|将 RM Browser 设为默认
Delete browsing data|ব্রাউজিং ডেটা মুছুন|ब्राउज़िंग डेटा मिटाएँ|حذف بيانات التصفح|Borrar datos de navegación|Effacer les données de navigation|Excluir dados de navegação|Удалить данные браузера|删除浏览数据
Add bookmark|বুকমার্ক যোগ করুন|बुकमार्क जोड़ें|إضافة إشارة مرجعية|Añadir marcador|Ajouter aux favoris|Adicionar favorito|Добавить закладку|添加书签
Add to bookmarks|বুকমার্কে যোগ করুন|बुकमार्क में जोड़ें|إضافة إلى الإشارات المرجعية|Añadir a marcadores|Ajouter aux favoris|Adicionar aos favoritos|Добавить в закладки|添加到书签
Remove bookmark|বুকমার্ক সরান|बुकमार्क हटाएँ|إزالة الإشارة المرجعية|Quitar marcador|Retirer le favori|Remover favorito|Удалить закладку|移除书签
Share…|শেয়ার…|शेयर करें…|مشاركة…|Compartir…|Partager…|Compartilhar…|Поделиться…|分享…
Share this page|এই পেজ শেয়ার করুন|यह पेज शेयर करें|مشاركة هذه الصفحة|Compartir esta página|Partager cette page|Compartilhar esta página|Поделиться страницей|分享此页面
Find in page|পেজে খুঁজুন|पेज में ढूँढें|البحث في الصفحة|Buscar en la página|Rechercher dans la page|Localizar na página|Найти на странице|在页面中查找
Close find in page|খোঁজা বন্ধ করুন|खोज बंद करें|إغلاق البحث في الصفحة|Cerrar búsqueda en la página|Fermer la recherche|Fechar busca na página|Закрыть поиск по странице|关闭页内查找
Previous match|আগের মিল|पिछला नतीजा|المطابقة السابقة|Coincidencia anterior|Résultat précédent|Resultado anterior|Предыдущее совпадение|上一个匹配项
Next match|পরের মিল|अगला नतीजा|المطابقة التالية|Coincidencia siguiente|Résultat suivant|Próximo resultado|Следующее совпадение|下一个匹配项
Translate|অনুবাদ|अनुवाद करें|ترجمة|Traducir|Traduire|Traduzir|Перевести|翻译
Translate…|অনুবাদ করুন…|अनुवाद करें…|ترجمة…|Traducir…|Traduire…|Traduzir…|Перевести…|翻译…
Listen to this page|এই পেজটি শুনুন|यह पेज सुनें|الاستماع إلى هذه الصفحة|Escuchar esta página|Écouter cette page|Ouvir esta página|Прослушать страницу|朗读此页面
Stop listening|শোনা বন্ধ করুন|सुनना बंद करें|إيقاف الاستماع|Dejar de escuchar|Arrêter l’écoute|Parar de ouvir|Остановить прослушивание|停止朗读
Listening to this page|পেজটি পড়ে শোনানো হচ্ছে|पेज सुनाया जा रहा है|جارٍ قراءة الصفحة|Escuchando esta página|Lecture de la page|Ouvindo esta página|Идёт чтение страницы|正在朗读此页面
Pause|বিরতি|रोकें|إيقاف مؤقت|Pausar|Pause|Pausar|Пауза|暂停
Resume|আবার শুরু|फिर शुरू करें|استئناف|Reanudar|Reprendre|Retomar|Продолжить|继续
Paused|বিরতিতে আছে|रुका हुआ|متوقف مؤقتًا|En pausa|En pause|Pausado|На паузе|已暂停
Show Reading mode|রিডিং মোড দেখান|रीडिंग मोड दिखाएँ|عرض وضع القراءة|Mostrar modo de lectura|Afficher le mode Lecture|Mostrar modo de leitura|Режим чтения|显示阅读模式
Exit Reading mode|রিডিং মোড বন্ধ করুন|रीडिंग मोड से बाहर निकलें|الخروج من وضع القراءة|Salir del modo de lectura|Quitter le mode Lecture|Sair do modo de leitura|Выйти из режима чтения|退出阅读模式
Desktop site|ডেস্কটপ সাইট|डेस्कटॉप साइट|إصدار سطح المكتب|Versión para ordenador|Version ordinateur|Versão para computador|Версия для ПК|桌面版网站
Add to Home screen|হোম স্ক্রিনে যোগ করুন|होम स्क्रीन पर जोड़ें|إضافة إلى الشاشة الرئيسية|Añadir a la pantalla de inicio|Ajouter à l’écran d’accueil|Adicionar à tela inicial|Добавить на главный экран|添加到主屏幕
Voice search|ভয়েস সার্চ|आवाज़ से खोजें|البحث الصوتي|Búsqueda por voz|Recherche vocale|Pesquisa por voz|Голосовой поиск|语音搜索
Search or type web address|খুঁজুন বা ওয়েব ঠিকানা লিখুন|खोजें या वेब पता लिखें|ابحث أو اكتب عنوان ويب|Busca o escribe una dirección web|Rechercher ou saisir une adresse|Pesquise ou digite um endereço|Поиск или ввод адреса|搜索或输入网址
Type a web address or something to search for.|ওয়েব ঠিকানা বা যা খুঁজতে চান তা লিখুন।|कोई वेब पता या खोजने के लिए कुछ लिखें।|اكتب عنوان ويب أو شيئًا للبحث عنه.|Escribe una dirección web o algo que buscar.|Saisissez une adresse ou une recherche.|Digite um endereço ou algo para pesquisar.|Введите адрес или поисковый запрос.|输入网址或要搜索的内容。
Address bar|অ্যাড্রেস বার|पता बार|شريط العناوين|Barra de direcciones|Barre d’adresse|Barra de endereço|Адресная строка|地址栏
Close the address bar|অ্যাড্রেস বার বন্ধ করুন|पता बार बंद करें|إغلاق شريط العناوين|Cerrar la barra de direcciones|Fermer la barre d’adresse|Fechar a barra de endereço|Закрыть адресную строку|关闭地址栏
New group|নতুন গ্রুপ|नया ग्रुप|مجموعة جديدة|Nuevo grupo|Nouveau groupe|Novo grupo|Новая группа|新建分组
New tab group|নতুন ট্যাব গ্রুপ|नया टैब ग्रुप|مجموعة علامات تبويب جديدة|Nuevo grupo de pestañas|Nouveau groupe d’onglets|Novo grupo de guias|Новая группа вкладок|新建标签页分组
Edit group|গ্রুপ সম্পাদনা|ग्रुप में बदलाव करें|تعديل المجموعة|Editar grupo|Modifier le groupe|Editar grupo|Изменить группу|编辑分组
Add tab to group|ট্যাব গ্রুপে যোগ করুন|टैब को ग्रुप में जोड़ें|إضافة علامة التبويب إلى مجموعة|Añadir pestaña a un grupo|Ajouter l’onglet à un groupe|Adicionar guia ao grupo|Добавить вкладку в группу|将标签页添加到分组
Add tab to new group|নতুন গ্রুপে ট্যাব যোগ করুন|टैब को नए ग्रुप में जोड़ें|إضافة إلى مجموعة جديدة|Añadir a un grupo nuevo|Ajouter à un nouveau groupe|Adicionar a um novo grupo|Добавить в новую группу|添加到新分组
Remove tab from group|গ্রুপ থেকে ট্যাব সরান|ग्रुप से टैब हटाएँ|إزالة من المجموعة|Quitar del grupo|Retirer du groupe|Remover do grupo|Убрать из группы|从分组中移除
Ungroup|গ্রুপ ভাঙুন|ग्रुप हटाएँ|فك التجميع|Desagrupar|Dissocier|Desagrupar|Разгруппировать|取消分组
Group name|গ্রুপের নাম|ग्रुप का नाम|اسم المجموعة|Nombre del grupo|Nom du groupe|Nome do grupo|Название группы|分组名称
Name|নাম|नाम|الاسم|Nombre|Nom|Nome|Название|名称
Colour|রং|रंग|اللون|Color|Couleur|Cor|Цвет|颜色
Group without a name|নামহীন গ্রুপ|बिना नाम का ग्रुप|مجموعة بلا اسم|Grupo sin nombre|Groupe sans nom|Grupo sem nome|Группа без названия|未命名分组
1 tab|১টি ট্যাব|1 टैब|علامة تبويب واحدة|1 pestaña|1 onglet|1 guia|1 вкладка|1 个标签页
{#} tabs|{#}টি ট্যাব|{#} टैब|علامات التبويب: {#}|{#} pestañas|{#} onglets|{#} guias|Вкладок: {#}|{#} 个标签页
Incognito tabs ({})|ইনকগনিটো ট্যাব ({})|गुप्त टैब ({})|علامات التصفح المتخفي ({})|Pestañas de incógnito ({})|Onglets privés ({})|Guias anônimas ({})|Вкладки инкогнито ({})|无痕标签页（{}）
Translate this page to|এই পেজ অনুবাদ করুন|इस पेज का अनुवाद करें|ترجمة هذه الصفحة إلى|Traducir esta página a|Traduire cette page en|Traduzir esta página para|Перевести страницу на|将此页面翻译为
Show original|মূল লেখা দেখান|मूल पेज दिखाएँ|عرض النص الأصلي|Mostrar original|Afficher l’original|Mostrar original|Показать оригинал|显示原文
One moment…|একটু অপেক্ষা করুন…|एक पल…|لحظة واحدة…|Un momento…|Un instant…|Um momento…|Подождите…|请稍候…
Your languages|আপনার ভাষা|आपकी भाषाएँ|لغاتك|Tus idiomas|Vos langues|Seus idiomas|Ваши языки|您的语言
All languages|সব ভাষা|सभी भाषाएँ|كل اللغات|Todos los idiomas|Toutes les langues|Todos os idiomas|Все языки|所有语言
No matches|কিছু পাওয়া যায়নি|कोई मिलान नहीं|لا توجد نتائج|Sin resultados|Aucun résultat|Nenhum resultado|Ничего не найдено|无匹配结果
The text of the page is sent to Google to be translated. The page stays at its own address.|অনুবাদের জন্য পেজের লেখা Google-এ পাঠানো হয়। পেজটি নিজের ঠিকানাতেই থাকে।|अनुवाद के लिए पेज का टेक्स्ट Google को भेजा जाता है। पेज अपने पते पर ही रहता है।|يُرسَل نص الصفحة إلى Google لترجمته. وتبقى الصفحة على عنوانها.|El texto de la página se envía a Google para traducirlo. La página sigue en su dirección.|Le texte de la page est envoyé à Google pour traduction. La page garde son adresse.|O texto da página é enviado ao Google para tradução. A página continua no mesmo endereço.|Текст страницы отправляется в Google для перевода. Адрес страницы не меняется.|页面文字会发送给 Google 进行翻译，页面网址保持不变。
There is nothing on this page to read aloud.|এই পেজে পড়ে শোনানোর কিছু নেই।|इस पेज पर पढ़कर सुनाने के लिए कुछ नहीं है।|لا يوجد في هذه الصفحة ما يُقرأ.|No hay nada que leer en voz alta en esta página.|Il n’y a rien à lire sur cette page.|Não há nada para ler em voz alta nesta página.|На странице нечего читать вслух.|此页面没有可朗读的内容。
There is no article on this page to show in Reading mode.|রিডিং মোডে দেখানোর মতো কোনো লেখা এই পেজে নেই।|रीडिंग मोड में दिखाने के लिए इस पेज पर कोई लेख नहीं है।|لا توجد مقالة لعرضها في وضع القراءة.|No hay ningún artículo para el modo de lectura.|Aucun article à afficher en mode Lecture.|Não há artigo para mostrar no modo de leitura.|Нет статьи для режима чтения.|此页面没有可在阅读模式中显示的文章。
Light|লাইট|हल्का|فاتح|Claro|Clair|Claro|Светлая|浅色
Dark|ডার্ক|गहरा|داكن|Oscuro|Sombre|Escuro|Тёмная|深色
System|সিস্টেম|सिस्टम|النظام|Sistema|Système|Sistema|Системная|跟随系统
Theme|থিম|थीम|المظهر|Tema|Thème|Tema|Тема|主题
Appearance|চেহারা|दिखावट|المظهر|Apariencia|Apparence|Aparência|Внешний вид|外观
Toolbar|টুলবার|टूलबार|شريط الأدوات|Barra de herramientas|Barre d’outils|Barra de ferramentas|Панель инструментов|工具栏
Toolbar shortcut|টুলবার শর্টকাট|टूलबार शॉर्टकट|اختصار شريط الأدوات|Atajo de la barra|Raccourci de la barre d’outils|Atalho da barra|Кнопка на панели|工具栏快捷按钮
Search engine|সার্চ ইঞ্জিন|खोज इंजन|محرك البحث|Buscador|Moteur de recherche|Mecanismo de pesquisa|Поисковая система|搜索引擎
Default browser|ডিফল্ট ব্রাউজার|डिफ़ॉल्ट ब्राउज़र|المتصفح الافتراضي|Navegador predeterminado|Navigateur par défaut|Navegador padrão|Браузер по умолчанию|默认浏览器
Autofill and passwords|অটোফিল ও পাসওয়ার্ড|ऑटोफ़िल और पासवर्ड|الملء التلقائي وكلمات المرور|Autocompletar y contraseñas|Saisie automatique et mots de passe|Preenchimento automático e senhas|Автозаполнение и пароли|自动填充和密码
Privacy|গোপনীয়তা|निजता|الخصوصية|Privacidad|Confidentialité|Privacidade|Конфиденциальность|隐私
Privacy and security|গোপনীয়তা ও নিরাপত্তা|निजता और सुरक्षा|الخصوصية والأمان|Privacidad y seguridad|Confidentialité et sécurité|Privacidade e segurança|Конфиденциальность и безопасность|隐私和安全
Site settings|সাইট সেটিংস|साइट सेटिंग|إعدادات المواقع|Configuración de sitios|Paramètres des sites|Configurações do site|Настройки сайтов|网站设置
Notifications|নোটিফিকেশন|सूचनाएँ|الإشعارات|Notificaciones|Notifications|Notificações|Уведомления|通知
Languages|ভাষা|भाषाएँ|اللغات|Idiomas|Langues|Idiomas|Языки|语言
Backup and Sync|ব্যাকআপ ও সিঙ্ক|बैकअप और सिंक|النسخ الاحتياطي والمزامنة|Copia de seguridad y sincronización|Sauvegarde et synchronisation|Backup e sincronização|Резервное копирование|备份和同步
Legal information|আইনি তথ্য|कानूनी जानकारी|المعلومات القانونية|Información legal|Informations légales|Informações legais|Правовая информация|法律信息
About RM Browser|RM Browser সম্পর্কে|RM Browser के बारे में|حول RM Browser|Acerca de RM Browser|À propos de RM Browser|Sobre o RM Browser|О браузере RM Browser|关于 RM Browser
Advanced|উন্নত|ऐडवांस|متقدم|Avanzado|Paramètres avancés|Avançado|Дополнительно|高级
Basics|সাধারণ|बुनियादी|الأساسيات|Básico|Général|Básico|Основные|基本
Search settings|সেটিংসে খুঁজুন|सेटिंग में खोजें|البحث في الإعدادات|Buscar en configuración|Rechercher dans les paramètres|Pesquisar configurações|Поиск настроек|搜索设置
Back to Settings|সেটিংসে ফিরুন|सेटिंग पर वापस जाएँ|العودة إلى الإعدادات|Volver a configuración|Retour aux paramètres|Voltar às configurações|Назад к настройкам|返回设置
Browser language|ব্রাউজারের ভাষা|ब्राउज़र की भाषा|لغة المتصفح|Idioma del navegador|Langue du navigateur|Idioma do navegador|Язык браузера|浏览器语言
Display RM Browser in|RM Browser যে ভাষায় দেখাবে|RM Browser इस भाषा में दिखाएँ|عرض RM Browser باللغة|Mostrar RM Browser en|Afficher RM Browser en|Exibir o RM Browser em|Язык интерфейса RM Browser|RM Browser 的显示语言
Automatic (device language)|স্বয়ংক্রিয় (ডিভাইসের ভাষা)|अपने-आप (डिवाइस की भाषा)|تلقائي (لغة الجهاز)|Automático (idioma del dispositivo)|Automatique (langue de l’appareil)|Automático (idioma do aparelho)|Автоматически (язык устройства)|自动（设备语言）
Menus and main screens. Some detailed text stays in English.|মেনু ও প্রধান স্ক্রিনগুলো অনুবাদ হয়। কিছু বিস্তারিত লেখা ইংরেজিতেই থাকে।|मेन्यू और मुख्य स्क्रीन। कुछ विस्तृत टेक्स्ट अंग्रेज़ी में रहता है।|القوائم والشاشات الرئيسية. تبقى بعض النصوص التفصيلية بالإنجليزية.|Menús y pantallas principales. Algunos textos detallados siguen en inglés.|Menus et écrans principaux. Certains textes détaillés restent en anglais.|Menus e telas principais. Alguns textos detalhados continuam em inglês.|Меню и основные экраны. Часть подробных текстов остаётся на английском.|菜单和主要页面。部分详细说明仍为英文。
Preferred languages|পছন্দের ভাষা|पसंदीदा भाषाएँ|اللغات المفضلة|Idiomas preferidos|Langues préférées|Idiomas preferidos|Предпочитаемые языки|首选语言
Websites in your languages|আপনার ভাষায় ওয়েবসাইট|आपकी भाषाओं में वेबसाइटें|المواقع بلغاتك|Sitios web en tus idiomas|Sites web dans vos langues|Sites nos seus idiomas|Сайты на ваших языках|以您的语言显示网站
Add languages|ভাষা যোগ করুন|भाषाएँ जोड़ें|إضافة لغات|Añadir idiomas|Ajouter des langues|Adicionar idiomas|Добавить языки|添加语言
Search languages|ভাষা খুঁজুন|भाषाएँ खोजें|البحث عن لغات|Buscar idiomas|Rechercher des langues|Pesquisar idiomas|Поиск языков|搜索语言
Spell check|বানান পরীক্ষা|वर्तनी की जाँच|التدقيق الإملائي|Corrector ortográfico|Correcteur orthographique|Verificação ortográfica|Проверка правописания|拼写检查
Google Translate|Google Translate|Google अनुवाद|ترجمة Google|Traductor de Google|Google Traduction|Google Tradutor|Google Переводчик|Google 翻译
Use Google Translate|Google Translate ব্যবহার করুন|Google अनुवाद इस्तेमाल करें|استخدام ترجمة Google|Usar el Traductor de Google|Utiliser Google Traduction|Usar o Google Tradutor|Использовать Google Переводчик|使用 Google 翻译
Translate into this language|এই ভাষায় অনুবাদ করুন|इस भाषा में अनुवाद करें|الترجمة إلى هذه اللغة|Traducir a este idioma|Traduire dans cette langue|Traduzir para este idioma|Переводить на этот язык|翻译成此语言
Show search suggestions|সার্চ সাজেশন দেখান|खोज के सुझाव दिखाएँ|عرض اقتراحات البحث|Mostrar sugerencias de búsqueda|Afficher les suggestions|Mostrar sugestões de pesquisa|Показывать подсказки поиска|显示搜索建议
Show home button|হোম বোতাম দেখান|होम बटन दिखाएँ|إظهار زر الصفحة الرئيسية|Mostrar botón de inicio|Afficher le bouton Accueil|Mostrar botão de início|Показывать кнопку «Домой»|显示主页按钮
Text size|লেখার আকার|टेक्स्ट का साइज़|حجم النص|Tamaño del texto|Taille du texte|Tamanho do texto|Размер текста|文字大小
Page zoom|পেজ জুম|पेज ज़ूम|تكبير الصفحة|Zoom de página|Zoom des pages|Zoom da página|Масштаб страницы|网页缩放
Off|বন্ধ|बंद|متوقف|Desactivado|Désactivé|Desativado|Выкл.|关闭
On|চালু|चालू|مفعّل|Activado|Activé|Ativado|Вкл.|开启
Security|নিরাপত্তা|सुरक्षा|الأمان|Seguridad|Sécurité|Segurança|Безопасность|安全
HTTPS only|শুধু HTTPS|सिर्फ़ HTTPS|HTTPS فقط|Solo HTTPS|HTTPS uniquement|Somente HTTPS|Только HTTPS|仅 HTTPS
Block trackers|ট্র্যাকার ব্লক করুন|ट्रैकर ब्लॉक करें|حظر أدوات التتبع|Bloquear rastreadores|Bloquer les traqueurs|Bloquear rastreadores|Блокировать трекеры|拦截跟踪器
Browsing data|ব্রাউজিং ডেটা|ब्राउज़िंग डेटा|بيانات التصفح|Datos de navegación|Données de navigation|Dados de navegação|Данные браузера|浏览数据
Clear browsing history|ব্রাউজিং ইতিহাস মুছুন|ब्राउज़िंग इतिहास मिटाएँ|مسح سجل التصفح|Borrar historial|Effacer l’historique|Limpar histórico|Очистить историю|清除浏览记录
Search history|ইতিহাসে খুঁজুন|इतिहास में खोजें|البحث في السجل|Buscar en el historial|Rechercher dans l’historique|Pesquisar no histórico|Поиск в истории|搜索历史记录
Search bookmarks|বুকমার্কে খুঁজুন|बुकमार्क में खोजें|البحث في الإشارات|Buscar en marcadores|Rechercher dans les favoris|Pesquisar favoritos|Поиск в закладках|搜索书签
No history yet|এখনো কোনো ইতিহাস নেই|अभी कोई इतिहास नहीं|لا يوجد سجل بعد|Aún no hay historial|Aucun historique|Ainda não há histórico|История пуста|暂无历史记录
No bookmarks yet|এখনো কোনো বুকমার্ক নেই|अभी कोई बुकमार्क नहीं|لا توجد إشارات بعد|Aún no hay marcadores|Aucun favori|Ainda não há favoritos|Закладок пока нет|暂无书签
No downloads yet|এখনো কোনো ডাউনলোড নেই|अभी कोई डाउनलोड नहीं|لا توجد تنزيلات بعد|Aún no hay descargas|Aucun téléchargement|Ainda não há downloads|Загрузок пока нет|暂无下载内容
Open file|ফাইল খুলুন|फ़ाइल खोलें|فتح الملف|Abrir archivo|Ouvrir le fichier|Abrir arquivo|Открыть файл|打开文件
Delete file|ফাইল ডিলিট করুন|फ़ाइल मिटाएँ|حذف الملف|Eliminar archivo|Supprimer le fichier|Excluir arquivo|Удалить файл|删除文件
Remove from list|তালিকা থেকে সরান|सूची से हटाएँ|إزالة من القائمة|Quitar de la lista|Retirer de la liste|Remover da lista|Убрать из списка|从列表中移除
Open containing folder|ফাইলের ফোল্ডার খুলুন|फ़ाइल वाला फ़ोल्डर खोलें|فتح المجلد المحتوي|Abrir carpeta contenedora|Ouvrir le dossier contenant|Abrir a pasta do arquivo|Открыть папку с файлом|打开所在文件夹
Rename|নাম বদলান|नाम बदलें|إعادة التسمية|Cambiar nombre|Renommer|Renomear|Переименовать|重命名
New name|নতুন নাম|नया नाम|الاسم الجديد|Nombre nuevo|Nouveau nom|Novo nome|Новое имя|新名称
More actions|আরও অপশন|और विकल्प|المزيد من الإجراءات|Más acciones|Plus d’actions|Mais ações|Другие действия|更多操作
All files|সব ফাইল|सभी फ़ाइलें|كل الملفات|Todos los archivos|Tous les fichiers|Todos os arquivos|Все файлы|所有文件
Documents|ডকুমেন্ট|दस्तावेज़|المستندات|Documentos|Documents|Documentos|Документы|文档
Images|ছবি|इमेज|الصور|Imágenes|Images|Imagens|Изображения|图片
Videos|ভিডিও|वीडियो|الفيديوهات|Vídeos|Vidéos|Vídeos|Видео|视频
Audio|অডিও|ऑडियो|الصوت|Audio|Audio|Áudio|Аудио|音频
Downloading…|ডাউনলোড হচ্ছে…|डाउनलोड हो रहा है…|جارٍ التنزيل…|Descargando…|Téléchargement…|Baixando…|Загрузка…|正在下载…
Download failed|ডাউনলোড ব্যর্থ|डाउनलोड नहीं हुआ|فشل التنزيل|Error de descarga|Échec du téléchargement|Falha no download|Ошибка загрузки|下载失败
Removed|সরানো হয়েছে|हटाया गया|تمت الإزالة|Eliminado|Supprimé|Removido|Удалено|已移除
Check for updates|আপডেট খুঁজুন|अपडेट देखें|التحقق من التحديثات|Buscar actualizaciones|Rechercher des mises à jour|Verificar atualizações|Проверить обновления|检查更新
Checking for updates…|আপডেট খোঁজা হচ্ছে…|अपडेट देखे जा रहे हैं…|جارٍ البحث عن تحديثات…|Buscando actualizaciones…|Recherche de mises à jour…|Verificando atualizações…|Проверка обновлений…|正在检查更新…
RM Browser is up to date.|RM Browser হালনাগাদ আছে।|RM Browser अप-टू-डेट है।|‏RM Browser محدَّث.|RM Browser está actualizado.|RM Browser est à jour.|O RM Browser está atualizado.|Установлена последняя версия RM Browser.|RM Browser 已是最新版本。
Update automatically|স্বয়ংক্রিয়ভাবে আপডেট|अपने-आप अपडेट करें|التحديث تلقائيًا|Actualizar automáticamente|Mettre à jour automatiquement|Atualizar automaticamente|Обновлять автоматически|自动更新
Download|ডাউনলোড|डाउनलोड करें|تنزيل|Descargar|Télécharger|Baixar|Скачать|下载
Install|ইনস্টল|इंस्टॉल करें|تثبيت|Instalar|Installer|Instalar|Установить|安装
Restart|রিস্টার্ট|रीस्टार्ट करें|إعادة التشغيل|Reiniciar|Redémarrer|Reiniciar|Перезапустить|重新启动
Restart now|এখনই রিস্টার্ট করুন|अभी रीस्टार्ट करें|إعادة التشغيل الآن|Reiniciar ahora|Redémarrer maintenant|Reiniciar agora|Перезапустить сейчас|立即重启
Try again|আবার চেষ্টা করুন|फिर कोशिश करें|إعادة المحاولة|Reintentar|Réessayer|Tentar novamente|Повторить|重试
Version|সংস্করণ|वर्शन|الإصدار|Versión|Version|Versão|Версия|版本
Password Manager|পাসওয়ার্ড ম্যানেজার|पासवर्ड मैनेजर|مدير كلمات المرور|Gestor de contraseñas|Gestionnaire de mots de passe|Gerenciador de senhas|Менеджер паролей|密码管理器
No passwords saved|কোনো পাসওয়ার্ড সেভ করা নেই|कोई पासवर्ड सेव नहीं है|لا توجد كلمات مرور محفوظة|No hay contraseñas guardadas|Aucun mot de passe enregistré|Nenhuma senha salva|Нет сохранённых паролей|没有已保存的密码
Offer to save passwords|পাসওয়ার্ড সেভ করার প্রস্তাব দিন|पासवर्ड सेव करने के लिए पूछें|عرض حفظ كلمات المرور|Preguntar si guardar contraseñas|Proposer d’enregistrer les mots de passe|Oferecer para salvar senhas|Предлагать сохранять пароли|提示保存密码
Suggest saved passwords|সেভ করা পাসওয়ার্ড সাজেস্ট করুন|सेव किए गए पासवर्ड सुझाएँ|اقتراح كلمات المرور المحفوظة|Sugerir contraseñas guardadas|Suggérer les mots de passe|Sugerir senhas salvas|Подсказывать сохранённые пароли|建议已保存的密码
Add password|পাসওয়ার্ড যোগ করুন|पासवर्ड जोड़ें|إضافة كلمة مرور|Añadir contraseña|Ajouter un mot de passe|Adicionar senha|Добавить пароль|添加密码
Edit password|পাসওয়ার্ড সম্পাদনা|पासवर्ड में बदलाव करें|تعديل كلمة المرور|Editar contraseña|Modifier le mot de passe|Editar senha|Изменить пароль|修改密码
Search passwords|পাসওয়ার্ড খুঁজুন|पासवर्ड खोजें|البحث في كلمات المرور|Buscar contraseñas|Rechercher des mots de passe|Pesquisar senhas|Поиск паролей|搜索密码
Site|সাইট|साइट|الموقع|Sitio|Site|Site|Сайт|网站
User name|ইউজার নেম|उपयोगकर्ता नाम|اسم المستخدم|Nombre de usuario|Nom d’utilisateur|Nome de usuário|Имя пользователя|用户名
Password|পাসওয়ার্ড|पासवर्ड|كلمة المرور|Contraseña|Mot de passe|Senha|Пароль|密码
Show|দেখান|दिखाएँ|إظهار|Mostrar|Afficher|Mostrar|Показать|显示
Hide|লুকান|छिपाएँ|إخفاء|Ocultar|Masquer|Ocultar|Скрыть|隐藏
Full name|পুরো নাম|पूरा नाम|الاسم الكامل|Nombre completo|Nom complet|Nome completo|Полное имя|全名
Company|প্রতিষ্ঠান|कंपनी|الشركة|Empresa|Société|Empresa|Компания|公司
Street address|রাস্তার ঠিকানা|गली का पता|عنوان الشارع|Calle y número|Adresse postale|Endereço|Улица, дом|街道地址
City|শহর|शहर|المدينة|Ciudad|Ville|Cidade|Город|城市
Country|দেশ|देश|البلد|País|Pays|País|Страна|国家/地区
Postal code|পোস্টাল কোড|पिन कोड|الرمز البريدي|Código postal|Code postal|CEP|Почтовый индекс|邮政编码
Phone|ফোন|फ़ोन|الهاتف|Teléfono|Téléphone|Telefone|Телефон|电话
Email|ইমেইল|ईमेल|البريد الإلكتروني|Correo electrónico|E-mail|E-mail|Эл. почта|电子邮件
Add address|ঠিকানা যোগ করুন|पता जोड़ें|إضافة عنوان|Añadir dirección|Ajouter une adresse|Adicionar endereço|Добавить адрес|添加地址
Ad blocker|বিজ্ঞাপন ব্লকার|विज्ञापन ब्लॉकर|مانع الإعلانات|Bloqueador de anuncios|Bloqueur de publicités|Bloqueador de anúncios|Блокировщик рекламы|广告拦截器
Tracker blocker|ট্র্যাকার ব্লকার|ट्रैकर ब्लॉकर|مانع التتبع|Bloqueador de rastreadores|Bloqueur de traqueurs|Bloqueador de rastreadores|Блокировщик трекеров|跟踪器拦截器
Pop-up blocker|পপ-আপ ব্লকার|पॉप-अप ब्लॉकर|مانع النوافذ المنبثقة|Bloqueador de ventanas emergentes|Bloqueur de pop-ups|Bloqueador de pop-ups|Блокировщик всплывающих окон|弹出式窗口拦截器
Hide cookie pop-ups|কুকি পপ-আপ লুকান|कुकी पॉप-अप छिपाएँ|إخفاء نوافذ ملفات الارتباط|Ocultar avisos de cookies|Masquer les bandeaux de cookies|Ocultar avisos de cookies|Скрывать окна о cookie|隐藏 Cookie 弹窗
Dark pages|ডার্ক পেজ|गहरे रंग वाले पेज|صفحات داكنة|Páginas oscuras|Pages sombres|Páginas escuras|Тёмные страницы|深色网页
Claude usage tracker|Claude ব্যবহার ট্র্যাকার|Claude उपयोग ट्रैकर|متتبع استخدام Claude|Medidor de uso de Claude|Suivi d’utilisation de Claude|Monitor de uso do Claude|Счётчик использования Claude|Claude 用量追踪器
Shows on claude.ai how long the chat is, how much of your session limit is used and when it resets.|claude.ai-তে দেখায় চ্যাট কত বড়, সেশন সীমার কতটা ব্যবহার হয়েছে আর কখন রিসেট হবে।|claude.ai पर दिखाता है कि चैट कितनी लंबी है, सेशन सीमा कितनी इस्तेमाल हुई और कब रीसेट होगी।|يعرض في claude.ai طول المحادثة وما استُخدم من حد الجلسة ووقت إعادة ضبطه.|Muestra en claude.ai la longitud del chat, cuánto límite de sesión has usado y cuándo se restablece.|Affiche sur claude.ai la longueur de la discussion, la part utilisée de la limite de session et sa réinitialisation.|Mostra no claude.ai o tamanho da conversa, quanto do limite da sessão foi usado e quando ele é redefinido.|Показывает на claude.ai длину чата, использованную часть лимита сессии и время сброса.|在 claude.ai 上显示对话长度、会话额度用量及重置时间。
It runs on claude.ai only. It reads your chat and limits from claude.ai with your own sign-in and sends nothing anywhere else.|এটি শুধু claude.ai-তে চলে। আপনার সাইন-ইন দিয়ে claude.ai থেকে চ্যাট ও সীমা পড়ে, অন্য কোথাও কিছু পাঠায় না।|यह सिर्फ़ claude.ai पर चलता है। आपके साइन-इन से claude.ai से चैट और सीमाएँ पढ़ता है और कहीं और कुछ नहीं भेजता।|يعمل على claude.ai فقط. يقرأ محادثتك وحدودك من claude.ai بتسجيل دخولك ولا يرسل شيئًا إلى أي مكان آخر.|Solo funciona en claude.ai. Lee tu chat y tus límites de claude.ai con tu sesión y no envía nada a otro sitio.|Il ne fonctionne que sur claude.ai. Il lit votre discussion et vos limites avec votre connexion et n’envoie rien ailleurs.|Funciona apenas no claude.ai. Lê sua conversa e seus limites com o seu login e não envia nada para outro lugar.|Работает только на claude.ai. Читает чат и лимиты с вашим входом и никуда больше ничего не отправляет.|仅在 claude.ai 上运行。用你的登录从 claude.ai 读取对话和额度，不向别处发送任何内容。
The chat length is an estimate. Claude's own instructions and thinking are not counted.|চ্যাটের দৈর্ঘ্য একটি আনুমানিক হিসাব। Claude-এর নিজস্ব নির্দেশনা ও চিন্তাভাবনা গণনায় নেই।|चैट की लंबाई अनुमान है। Claude के अपने निर्देश और सोच गिने नहीं जाते।|طول المحادثة تقديري. لا تُحتسب تعليمات Claude وتفكيره.|La longitud del chat es una estimación. No se cuentan las instrucciones ni el razonamiento de Claude.|La longueur est une estimation. Les instructions et la réflexion de Claude ne sont pas comptées.|O tamanho da conversa é uma estimativa. As instruções e o raciocínio do Claude não são contados.|Длина чата — оценка. Инструкции и размышления Claude не учитываются.|对话长度为估算值，不含 Claude 自身的指令和思考。
On a free account the session figure shows after your next message.|ফ্রি অ্যাকাউন্টে সেশনের হিসাব পরের মেসেজের পর দেখা যায়।|मुफ़्त खाते में सेशन का आँकड़ा अगले संदेश के बाद दिखता है।|في الحساب المجاني يظهر رقم الجلسة بعد رسالتك التالية.|En una cuenta gratuita, el dato de sesión aparece tras tu siguiente mensaje.|Avec un compte gratuit, le chiffre de session apparaît après votre prochain message.|Na conta gratuita, o número da sessão aparece após a próxima mensagem.|На бесплатном аккаунте данные сессии появляются после следующего сообщения.|免费账户在下一条消息后显示会话用量。
It uses addresses claude.ai does not publish, so a change at Claude can stop it.|এটি claude.ai-এর অপ্রকাশিত ঠিকানা ব্যবহার করে, তাই Claude বদলালে এটি বন্ধ হয়ে যেতে পারে।|यह claude.ai के अप्रकाशित पतों का उपयोग करता है, इसलिए Claude में बदलाव से यह रुक सकता है।|يستخدم عناوين غير منشورة في claude.ai، لذا قد يوقفه أي تغيير في Claude.|Usa direcciones no publicadas de claude.ai, así que un cambio en Claude puede detenerlo.|Il utilise des adresses non publiées de claude.ai ; un changement peut donc l’arrêter.|Usa endereços não publicados do claude.ai, então uma mudança no Claude pode pará-lo.|Использует неопубликованные адреса claude.ai, поэтому изменения в Claude могут его отключить.|它使用 claude.ai 未公开的接口，Claude 一旦改动就可能失效。
Search extensions|এক্সটেনশন খুঁজুন|एक्सटेंशन खोजें|البحث في الإضافات|Buscar extensiones|Rechercher des extensions|Pesquisar extensões|Поиск расширений|搜索扩展程序
Location|লোকেশন|जगह की जानकारी|الموقع الجغرافي|Ubicación|Position|Localização|Местоположение|位置信息
Camera|ক্যামেরা|कैमरा|الكاميرا|Cámara|Caméra|Câmera|Камера|摄像头
Microphone|মাইক্রোফোন|माइक्रोफ़ोन|الميكروفون|Micrófono|Micro|Microfone|Микрофон|麦克风
Third-party cookies|থার্ড-পার্টি কুকি|तीसरे पक्ष की कुकी|ملفات ارتباط الطرف الثالث|Cookies de terceros|Cookies tiers|Cookies de terceiros|Сторонние cookie|第三方 Cookie
All sites|সব সাইট|सभी साइटें|كل المواقع|Todos los sitios|Tous les sites|Todos os sites|Все сайты|所有网站
Permissions|অনুমতি|अनुमतियाँ|الأذونات|Permisos|Autorisations|Permissões|Разрешения|权限
Content|কনটেন্ট|कॉन्टेंट|المحتوى|Contenido|Contenu|Conteúdo|Контент|内容
Ask first|আগে জিজ্ঞেস করুন|पहले पूछें|السؤال أولًا|Preguntar antes|Demander d’abord|Perguntar antes|Сначала спрашивать|先询问
Allowed|অনুমোদিত|अनुमति है|مسموح|Permitido|Autorisé|Permitido|Разрешено|已允许
Blocked|ব্লক করা|ब्लॉक है|محظور|Bloqueado|Bloqué|Bloqueado|Заблокировано|已屏蔽
Add site|সাইট যোগ করুন|साइट जोड़ें|إضافة موقع|Añadir sitio|Ajouter un site|Adicionar site|Добавить сайт|添加网站
Account|অ্যাকাউন্ট|खाता|الحساب|Cuenta|Compte|Conta|Аккаунт|账号
Connect|সংযুক্ত করুন|कनेक्ट करें|ربط|Conectar|Connecter|Conectar|Подключить|连接
Disconnect|সংযোগ বিচ্ছিন্ন করুন|डिसकनेक्ट करें|قطع الاتصال|Desconectar|Déconnecter|Desconectar|Отключить|断开连接
Not connected|সংযুক্ত নয়|कनेक्ट नहीं है|غير متصل|Sin conexión|Non connecté|Não conectado|Не подключено|未连接
Connected|সংযুক্ত|कनेक्ट है|متصل|Conectado|Connecté|Conectado|Подключено|已连接
Back up now|এখনই ব্যাকআপ নিন|अभी बैकअप लें|النسخ الآن|Hacer copia ahora|Sauvegarder maintenant|Fazer backup agora|Создать копию сейчас|立即备份
Backup is on|ব্যাকআপ চালু|बैकअप चालू है|النسخ الاحتياطي مفعّل|Copia de seguridad activada|Sauvegarde activée|Backup ativado|Резервное копирование включено|备份已开启
Backup is off|ব্যাকআপ বন্ধ|बैकअप बंद है|النسخ الاحتياطي متوقف|Copia de seguridad desactivada|Sauvegarde désactivée|Backup desativado|Резервное копирование выключено|备份已关闭
Restore|রিস্টোর|वापस लाएँ|استعادة|Restaurar|Restaurer|Restaurar|Восстановить|恢复
Schedule|সময়সূচি|शेड्यूल|الجدولة|Programación|Programmation|Programação|Расписание|备份时间
Daily|প্রতিদিন|हर दिन|يوميًا|Cada día|Tous les jours|Diariamente|Ежедневно|每天
Weekly|প্রতি সপ্তাহে|हर हफ़्ते|أسبوعيًا|Cada semana|Toutes les semaines|Semanalmente|Еженедельно|每周
Wi-Fi only|শুধু Wi-Fi|सिर्फ़ वाई-फ़ाई|Wi-Fi فقط|Solo con Wi-Fi|Wi-Fi uniquement|Somente Wi-Fi|Только по Wi-Fi|仅限 Wi-Fi
Start browsing|ব্রাউজিং শুরু করুন|ब्राउज़ करना शुरू करें|ابدأ التصفح|Empezar a navegar|Commencer à naviguer|Começar a navegar|Начать просмотр|开始浏览
Welcome to RM Browser|RM Browser-এ স্বাগতম|RM Browser में आपका स्वागत है|مرحبًا بك في RM Browser|Te damos la bienvenida a RM Browser|Bienvenue dans RM Browser|Boas-vindas ao RM Browser|Добро пожаловать в RM Browser|欢迎使用 RM Browser
You’ve gone Incognito|আপনি ইনকগনিটোতে আছেন|आप गुप्त मोड में हैं|أنت الآن في التصفح المتخفي|Estás en modo incógnito|Vous êtes en navigation privée|Você está no modo anônimo|Вы в режиме инкогнито|您已进入无痕模式
Set up|সেট আপ করুন|सेट अप करें|إعداد|Configurar|Configurer|Configurar|Настроить|设置
Terms of Service|ব্যবহারের শর্তাবলি|सेवा की शर्तें|شروط الخدمة|Términos del servicio|Conditions d’utilisation|Termos de Serviço|Условия использования|服务条款
Privacy Policy|গোপনীয়তা নীতি|निजता नीति|سياسة الخصوصية|Política de privacidad|Règles de confidentialité|Política de Privacidade|Политика конфиденциальности|隐私权政策
Open source licenses|ওপেন সোর্স লাইসেন্স|ओपन सोर्स लाइसेंस|تراخيص المصدر المفتوح|Licencias de código abierto|Licences open source|Licenças de código aberto|Лицензии открытого ПО|开源许可
Search tabs|ট্যাব খুঁজুন|टैब खोजें|البحث في علامات التبويب|Buscar pestañas|Rechercher des onglets|Pesquisar guias|Поиск вкладок|搜索标签页
Minimize|ছোট করুন|छोटा करें|تصغير|Minimizar|Réduire|Minimizar|Свернуть|最小化
Maximize|বড় করুন|बड़ा करें|تكبير|Maximizar|Agrandir|Maximizar|Развернуть|最大化
Recent downloads|সাম্প্রতিক ডাউনলোড|हाल के डाउनलोड|التنزيلات الأخيرة|Descargas recientes|Téléchargements récents|Downloads recentes|Недавние загрузки|最近下载
Show all downloads|সব ডাউনলোড দেখান|सभी डाउनलोड दिखाएँ|عرض كل التنزيلات|Ver todas las descargas|Afficher tous les téléchargements|Mostrar todos os downloads|Все загрузки|显示所有下载内容
Save password?|পাসওয়ার্ড সেভ করবেন?|पासवर्ड सेव करें?|حفظ كلمة المرور؟|¿Guardar contraseña?|Enregistrer le mot de passe ?|Salvar senha?|Сохранить пароль?|要保存密码吗？
Update password?|পাসওয়ার্ড আপডেট করবেন?|पासवर्ड अपडेट करें?|تحديث كلمة المرور؟|¿Actualizar contraseña?|Mettre à jour le mot de passe ?|Atualizar senha?|Обновить пароль?|要更新密码吗？
Not now|এখন না|अभी नहीं|ليس الآن|Ahora no|Pas maintenant|Agora não|Не сейчас|以后再说
Site information|সাইটের তথ্য|साइट की जानकारी|معلومات الموقع|Información del sitio|Informations sur le site|Informações do site|Информация о сайте|网站信息
Connection|সংযোগ|कनेक्शन|الاتصال|Conexión|Connexion|Conexão|Соединение|连接
Connection is secure|সংযোগ নিরাপদ|कनेक्शन सुरक्षित है|الاتصال آمن|La conexión es segura|La connexion est sécurisée|A conexão é segura|Соединение защищено|连接是安全的
Connection is not secure|সংযোগ নিরাপদ নয়|कनेक्शन सुरक्षित नहीं है|الاتصال غير آمن|La conexión no es segura|La connexion n’est pas sécurisée|A conexão não é segura|Соединение не защищено|连接不安全
Certificate problem|সার্টিফিকেটে সমস্যা|सर्टिफ़िकेट में समस्या|مشكلة في الشهادة|Problema con el certificado|Problème de certificat|Problema no certificado|Проблема с сертификатом|证书有问题
This page was loaded over HTTPS, so what you send to it, such as passwords, is encrypted on the way. That does not say who runs the site.|পেজটি HTTPS দিয়ে লোড হয়েছে, তাই পাসওয়ার্ডের মতো যা পাঠান তা পথে এনক্রিপ্ট থাকে। সাইটটি কে চালায়, তা এতে বোঝা যায় না।|यह पेज HTTPS से लोड हुआ है, इसलिए पासवर्ड जैसी भेजी गई जानकारी रास्ते में एन्क्रिप्ट रहती है। इससे यह पता नहीं चलता कि साइट कौन चलाता है।|حُمّلت هذه الصفحة عبر HTTPS، لذا يُشفَّر ما ترسله إليها، مثل كلمات المرور، أثناء نقله. لكن هذا لا يبين من يدير الموقع.|Esta página se cargó con HTTPS, así que lo que envías, como las contraseñas, viaja cifrado. Eso no dice quién gestiona el sitio.|Cette page a été chargée en HTTPS : ce que vous lui envoyez, comme vos mots de passe, est chiffré en chemin. Cela ne dit pas qui gère le site.|Esta página foi carregada por HTTPS, então o que você envia, como senhas, segue criptografado. Isso não diz quem administra o site.|Страница загружена по HTTPS, поэтому всё, что вы отправляете, например пароли, шифруется при передаче. Это не говорит о том, кто управляет сайтом.|此页面通过 HTTPS 加载，您发送的内容（例如密码）在传输中会加密。但这并不能说明网站由谁运营。
This page uses HTTP. Don’t type passwords or card numbers here: others on the network could read them.|পেজটি HTTP ব্যবহার করে। এখানে পাসওয়ার্ড বা কার্ড নম্বর লিখবেন না: নেটওয়ার্কের অন্যরা তা পড়তে পারে।|यह पेज HTTP इस्तेमाल करता है। यहाँ पासवर्ड या कार्ड नंबर न लिखें: नेटवर्क पर दूसरे लोग उन्हें पढ़ सकते हैं।|تستخدم هذه الصفحة HTTP. لا تكتب هنا كلمات مرور أو أرقام بطاقات، فقد يقرؤها آخرون على الشبكة.|Esta página usa HTTP. No escribas contraseñas ni números de tarjeta: otros en la red podrían leerlos.|Cette page utilise HTTP. N’y saisissez ni mot de passe ni numéro de carte : d’autres sur le réseau pourraient les lire.|Esta página usa HTTP. Não digite senhas nem números de cartão: outras pessoas na rede podem lê-los.|Эта страница использует HTTP. Не вводите здесь пароли и номера карт: их могут прочитать другие в сети.|此页面使用 HTTP。请勿在此输入密码或卡号：网络上的其他人可能会读取。
This site’s security certificate was not accepted. Don’t type anything private here.|সাইটটির নিরাপত্তা সার্টিফিকেট গ্রহণ করা হয়নি। এখানে ব্যক্তিগত কিছু লিখবেন না।|इस साइट का सुरक्षा सर्टिफ़िकेट स्वीकार नहीं हुआ। यहाँ कोई निजी जानकारी न लिखें।|لم تُقبل شهادة أمان هذا الموقع. لا تكتب أي شيء خاص هنا.|No se aceptó el certificado de seguridad de este sitio. No escribas nada privado.|Le certificat de sécurité de ce site n’a pas été accepté. N’y saisissez rien de personnel.|O certificado de segurança deste site não foi aceito. Não digite nada privado aqui.|Сертификат безопасности этого сайта не принят. Не вводите здесь личные данные.|此网站的安全证书未被接受。请勿在此输入任何私密信息。
Cookies and site data|কুকি ও সাইটের ডেটা|कुकी और साइट डेटा|ملفات تعريف الارتباط وبيانات الموقع|Cookies y datos del sitio|Cookies et données du site|Cookies e dados do site|Файлы cookie и данные сайта|Cookie 和网站数据
Cookies this page can read:|এই পেজ যতগুলো কুকি পড়তে পারে:|यह पेज जितनी कुकी पढ़ सकता है:|ملفات تعريف الارتباط التي يمكن لهذه الصفحة قراءتها:|Cookies que esta página puede leer:|Cookies que cette page peut lire :|Cookies que esta página pode ler:|Файлы cookie, доступные странице:|此页面可读取的 Cookie：
This signs you out of the site and removes what it saved on this computer.|এতে সাইট থেকে সাইন আউট হবেন এবং এই কম্পিউটারে সাইটটি যা রেখেছে তা মুছে যাবে।|इससे आप साइट से साइन आउट हो जाएँगे और इस कंप्यूटर पर सहेजा गया इसका डेटा हट जाएगा।|سيؤدي هذا إلى تسجيل خروجك من الموقع وحذف ما حفظه على هذا الكمبيوتر.|Se cerrará tu sesión en el sitio y se borrará lo que guardó en este ordenador.|Vous serez déconnecté du site et ce qu’il a enregistré sur cet ordinateur sera supprimé.|Você sairá do site e o que ele salvou neste computador será removido.|Вы выйдете из аккаунта на сайте, а сохранённые им на компьютере данные будут удалены.|您将退出该网站，它在此电脑上保存的内容会被删除。
Sites use cookies and saved data to keep you signed in and to remember your choices.|সাইন ইন রাখতে ও আপনার পছন্দ মনে রাখতে সাইট কুকি ও সেভ করা ডেটা ব্যবহার করে।|साइटें आपको साइन इन रखने और आपकी पसंद याद रखने के लिए कुकी और सहेजा डेटा इस्तेमाल करती हैं।|تستخدم المواقع ملفات تعريف الارتباط والبيانات المحفوظة لإبقائك مسجلاً ولتذكّر اختياراتك.|Los sitios usan cookies y datos guardados para mantener tu sesión y recordar tus preferencias.|Les sites utilisent des cookies et des données pour vous garder connecté et retenir vos choix.|Os sites usam cookies e dados salvos para manter você conectado e lembrar suas escolhas.|Сайты используют cookie и сохранённые данные, чтобы не выходить из аккаунта и помнить ваш выбор.|网站使用 Cookie 和已保存的数据让您保持登录并记住您的选择。
Delete site data|সাইটের ডেটা মুছুন|साइट डेटा मिटाएँ|حذف بيانات الموقع|Borrar datos del sitio|Supprimer les données du site|Excluir dados do site|Удалить данные сайта|删除网站数据
Delete and sign out|মুছে সাইন আউট করুন|मिटाकर साइन आउट करें|حذف وتسجيل الخروج|Borrar y cerrar sesión|Supprimer et se déconnecter|Excluir e sair|Удалить и выйти|删除并退出
wants to|অনুমতি চায়|अनुमति चाहता है|يريد|quiere|souhaite|quer|запрашивает разрешение|请求权限
Show notifications|নোটিফিকেশন দেখাতে|सूचनाएँ दिखाना|إظهار الإشعارات|Mostrar notificaciones|Afficher des notifications|Mostrar notificações|Показывать уведомления|显示通知
Allow|অনুমতি দিন|अनुमति दें|سماح|Permitir|Autoriser|Permitir|Разрешить|允许
Block|ব্লক করুন|ब्लॉक करें|حظر|Bloquear|Bloquer|Bloquear|Блокировать|拦截
RM Browser is now your default browser|RM Browser এখন আপনার ডিফল্ট ব্রাউজার|RM Browser अब आपका डिफ़ॉल्ट ब्राउज़र है|أصبح RM Browser متصفحك الافتراضي|RM Browser es ahora tu navegador predeterminado|RM Browser est maintenant votre navigateur par défaut|O RM Browser agora é o seu navegador padrão|RM Browser теперь ваш браузер по умолчанию|RM Browser 现在是您的默认浏览器
Never for this site|এই সাইটের জন্য কখনো নয়|इस साइट के लिए कभी नहीं|أبدًا لهذا الموقع|Nunca en este sitio|Jamais pour ce site|Nunca para este site|Никогда для этого сайта|永不保存此网站
Passwords and addresses|পাসওয়ার্ড ও ঠিকানা|पासवर्ड और पते|كلمات المرور والعناوين|Contraseñas y direcciones|Mots de passe et adresses|Senhas e endereços|Пароли и адреса|密码和地址
HTTPS only, trackers, browsing history|শুধু HTTPS, ট্র্যাকার, ব্রাউজিং ইতিহাস|सिर्फ़ HTTPS, ट्रैकर, ब्राउज़िंग इतिहास|HTTPS فقط وأدوات التتبع وسجل التصفح|Solo HTTPS, rastreadores, historial|HTTPS uniquement, traqueurs, historique|Somente HTTPS, rastreadores, histórico|Только HTTPS, трекеры, история|仅 HTTPS、跟踪器、浏览记录
{#} add-ons are on|{#}টি অ্যাড-অন চালু|{#} ऐड-ऑन चालू हैं|الإضافات المفعّلة: {#}|{#} complementos activados|{#} modules activés|{#} complementos ativados|Включено дополнений: {#}|已开启 {#} 个插件
Based on your usage|আপনার ব্যবহার অনুযায়ী|आपके इस्तेमाल के आधार पर|استنادًا إلى استخدامك|Según tu uso|Selon votre utilisation|Com base no seu uso|По вашим действиям|根据您的使用情况
In your phone’s settings|ফোনের সেটিংসে|फ़ोन की सेटिंग में|في إعدادات هاتفك|En los ajustes del teléfono|Dans les paramètres du téléphone|Nas configurações do telefone|В настройках телефона|在手机设置中
Theme: {}, text size {}|থিম: {}, লেখার আকার {}|थीम: {}, टेक्स्ट साइज़ {}|المظهر: {}، حجم النص {}|Tema: {}, tamaño del texto {}|Thème : {}, taille du texte {}|Tema: {}, tamanho do texto {}|Тема: {}, размер текста {}|主题：{}，文字大小 {}
Location, camera, microphone, cookies|লোকেশন, ক্যামেরা, মাইক্রোফোন, কুকি|जगह, कैमरा, माइक्रोफ़ोन, कुकी|الموقع والكاميرا والميكروفون وملفات الارتباط|Ubicación, cámara, micrófono, cookies|Position, caméra, micro, cookies|Localização, câmera, microfone, cookies|Геоданные, камера, микрофон, cookie|位置、摄像头、麦克风、Cookie
Saved to the Downloads folder on this phone|এই ফোনের Downloads ফোল্ডারে সেভ হয়|इस फ़ोन के Downloads फ़ोल्डर में सेव होती हैं|تُحفظ في مجلد التنزيلات بهذا الهاتف|Se guardan en la carpeta Descargas del teléfono|Enregistrés dans le dossier Téléchargements|Salvos na pasta Downloads deste telefone|Сохраняются в папку загрузок телефона|保存到本机的下载文件夹
Licenses, terms and privacy|লাইসেন্স, শর্তাবলি ও গোপনীয়তা|लाइसेंस, शर्तें और निजता|التراخيص والشروط والخصوصية|Licencias, términos y privacidad|Licences, conditions et confidentialité|Licenças, termos e privacidade|Лицензии, условия и конфиденциальность|许可、条款和隐私权
Version {}|সংস্করণ {}|वर्शन {}|الإصدار {}|Versión {}|Version {}|Versão {}|Версия {}|版本 {}
{} · Google Translate off|{} · Google Translate বন্ধ|{} · Google अनुवाद बंद|{} · ترجمة Google متوقفة|{} · Traductor desactivado|{} · Traduction désactivée|{} · Tradutor desativado|{} · Переводчик выключен|{} · Google 翻译已关闭
{} · Google Translate on|{} · Google Translate চালু|{} · Google अनुवाद चालू|{} · ترجمة Google مفعّلة|{} · Traductor activado|{} · Traduction activée|{} · Tradutor ativado|{} · Переводчик включён|{} · Google 翻译已开启
Mode|মোড|मोड|الوضع|Modo|Mode|Modo|Режим|模式
System follows your phone.|‘সিস্টেম’ ফোনের সেটিং অনুসরণ করে।|‘सिस्टम’ आपके फ़ोन के मुताबिक चलता है।|«النظام» يتبع إعداد هاتفك.|«Sistema» sigue a tu teléfono.|« Système » suit votre téléphone.|“Sistema” acompanha o telefone.|«Системная» — как в телефоне.|“跟随系统”即跟随手机设置。
A Home button in the address bar.|অ্যাড্রেস বারে হোম বোতাম।|पता बार में होम बटन।|زر الصفحة الرئيسية في شريط العناوين.|Un botón de inicio en la barra de direcciones.|Un bouton Accueil dans la barre d’adresse.|Um botão de início na barra de endereço.|Кнопка «Домой» в адресной строке.|在地址栏显示主页按钮。
New tab page|নতুন ট্যাব পেজ|नया टैब पेज|صفحة علامة التبويب الجديدة|Página de nueva pestaña|Page Nouvel onglet|Página Nova guia|Страница новой вкладки|新标签页
Pages|পেজ|पेज|الصفحات|Páginas|Pages|Páginas|Страницы|网页
{#} saved|{#}টি সেভ করা|{#} सेव हैं|المحفوظة: {#}|{#} guardados|{#} enregistrés|{#} salvos|Сохранено: {#}|已保存 {#} 项
Contact info|যোগাযোগের তথ্য|संपर्क जानकारी|معلومات الاتصال|Información de contacto|Coordonnées|Dados de contato|Контактные данные|联系信息
Suggest saved addresses|সেভ করা ঠিকানা সাজেস্ট করুন|सेव किए गए पते सुझाएँ|اقتراح العناوين المحفوظة|Sugerir direcciones guardadas|Suggérer les adresses|Sugerir endereços salvos|Подсказывать сохранённые адреса|建议已保存的地址
No site has a saved choice|কোনো সাইটের পছন্দ সেভ করা নেই|किसी साइट की पसंद सेव नहीं है|لا توجد خيارات محفوظة لأي موقع|Ningún sitio tiene una opción guardada|Aucun choix enregistré|Nenhum site tem escolha salva|Нет сохранённых настроек сайтов|没有已保存的网站设置
Third-party cookies are blocked|থার্ড-পার্টি কুকি ব্লক করা|तीसरे पक्ष की कुकी ब्लॉक हैं|ملفات الطرف الثالث محظورة|Cookies de terceros bloqueadas|Cookies tiers bloqués|Cookies de terceiros bloqueados|Сторонние cookie заблокированы|已屏蔽第三方 Cookie
Phone permissions|ফোনের অনুমতি|फ़ोन की अनुमतियाँ|أذونات الهاتف|Permisos del teléfono|Autorisations du téléphone|Permissões do telefone|Разрешения телефона|手机权限
Open Downloads folder|Downloads ফোল্ডার খুলুন|Downloads फ़ोल्डर खोलें|فتح مجلد التنزيلات|Abrir carpeta Descargas|Ouvrir le dossier Téléchargements|Abrir a pasta Downloads|Открыть папку загрузок|打开下载文件夹
Built in|বিল্ট-ইন|पहले से मौजूद|مدمجة|Integrado|Intégré|Integrado|Встроено|内置
Details|বিস্তারিত|ब्यौरा|التفاصيل|Detalles|Détails|Detalhes|Подробнее|详情
Sites where add-ons are paused|যেসব সাইটে অ্যাড-অন বন্ধ|जिन साइटों पर ऐड-ऑन रुके हैं|مواقع أُوقفت فيها الإضافات|Sitios con complementos en pausa|Sites où les modules sont en pause|Sites com complementos pausados|Сайты с приостановленными дополнениями|已暂停插件的网站
None. Every add-on works on every site.|কোনোটি নেই। সব সাইটে সব অ্যাড-অন চলে।|कोई नहीं। हर ऐड-ऑन हर साइट पर चलता है।|لا شيء. كل الإضافات تعمل في كل المواقع.|Ninguno. Todo funciona en todos los sitios.|Aucun. Tous les modules sont actifs partout.|Nenhum. Tudo funciona em todos os sites.|Нет. Все дополнения работают везде.|无。所有插件在所有网站上都生效。
Private tabs never write to history.|প্রাইভেট ট্যাব ইতিহাসে কিছু লেখে না।|निजी टैब इतिहास में कुछ दर्ज नहीं करते।|علامات التبويب الخاصة لا تُسجَّل في السجل.|Las pestañas privadas no guardan historial.|Les onglets privés n’écrivent rien dans l’historique.|Guias privadas não gravam histórico.|Приватные вкладки не сохраняются в истории.|隐私标签页不会写入历史记录。
Check for spelling errors when you type text on web pages|ওয়েব পেজে লেখার সময় বানান পরীক্ষা করুন|वेब पेज पर लिखते समय वर्तनी जाँचें|التدقيق الإملائي أثناء الكتابة في صفحات الويب|Revisar la ortografía al escribir en la web|Vérifier l’orthographe lors de la saisie|Verificar a ortografia ao digitar em sites|Проверять правописание при вводе на сайтах|在网页上输入文字时检查拼写
This language is used when translating pages|পেজ অনুবাদের সময় এই ভাষা ব্যবহার হয়|पेज का अनुवाद इस भाषा में होता है|تُستخدم هذه اللغة عند ترجمة الصفحات|Se usa al traducir páginas|Utilisée pour traduire les pages|Usado ao traduzir páginas|Используется для перевода страниц|翻译网页时使用此语言
Files are saved to your system Downloads folder.|ফাইল সিস্টেমের Downloads ফোল্ডারে সেভ হয়।|फ़ाइलें सिस्टम के Downloads फ़ोल्डर में सेव होती हैं।|تُحفظ الملفات في مجلد التنزيلات بالنظام.|Los archivos se guardan en Descargas.|Les fichiers vont dans le dossier Téléchargements.|Os arquivos são salvos na pasta Downloads.|Файлы сохраняются в папку загрузок системы.|文件会保存到系统的下载文件夹。
`;

  let table = null;
  let patterns = [];
  let code = '';

  /** The language that is shown: the chosen one, or the device's when nothing is chosen; '' means English. */
  const pick = wanted => {
    const raw = String(wanted || (typeof navigator === 'object' && navigator.language) || '');
    const base = raw.toLowerCase().split(/[-_]/)[0];
    return CODES.indexOf(base) >= 0 ? base : '';
  };

  const use = wanted => {
    const next = pick(wanted);
    if (table && next === code) return false;
    code = next;
    table = new Map();
    patterns = [];
    const at = CODES.indexOf(code);
    if (at < 0) return true;
    for (const line of DATA.split('\n')) {
      if (!line) continue;
      const p = line.split('|');
      const to = p[at + 1];
      if (!to) continue;
      if (/\{#?\}/.test(p[0])) {
        const src = p[0].split(/(\{#?\})/).map(x => (x === '{}' ? '(.{1,40}?)' : x === '{#}' ? '(\\d+)' : x.replace(/[.*+?^$()|[\]\\{}]/g, '\\$&'))).join('');
        patterns.push([new RegExp('^' + src + '$'), to]);
      } else table.set(p[0], to);
    }
    return true;
  };

  /** One text in the chosen language, with its spaces kept. Unknown text comes back as it is. */
  const tr = text => {
    if (!code) return text;
    const parts = /^(\s*)([\s\S]*?)(\s*)$/.exec(String(text));
    const key = parts[2].replace(/\s+/g, ' ');
    if (!key) return text;
    let out = table.get(key);
    if (out === undefined) {
      for (const [re, to] of patterns) {
        const m = re.exec(key);
        if (m) {
          let i = 0;
          out = to.replace(/\{#?\}/g, () => tr(m[++i]));
          break;
        }
      }
    }
    return out === undefined ? text : parts[1] + out + parts[3];
  };

  // What each node said in English, so that another language can be chosen later.
  const seen = new WeakMap();
  const swap = (node, slot, now, write) => {
    let memo = seen.get(node);
    if (!memo) seen.set(node, (memo = {}));
    const old = memo[slot];
    const source = old && old.out === now ? old.src : now;
    const out = tr(source);
    memo[slot] = { src: source, out };
    if (out !== now) write(out);
  };

  const ATTRS = ['aria-label', 'placeholder', 'title'];
  // translate="no" marks the person's own words (page titles, names): they are never changed.
  const skip = el => !!(el && el.closest && el.closest('[translate="no"],script,style,textarea'));
  const one = n => {
    if (n.nodeType === 3) {
      if (!skip(n.parentElement)) swap(n, 'text', n.nodeValue, v => { n.nodeValue = v; });
    } else if (n.nodeType === 1) {
      // a marked element keeps its text, but its own label is the browser's ("Remove", "Close tab")
      for (const a of ATTRS) {
        if (n.hasAttribute(a) && !(a === 'title' && skip(n))) swap(n, a, n.getAttribute(a), v => n.setAttribute(a, v));
      }
    }
  };
  const all = top => {
    one(top);
    const walk = top.ownerDocument.createTreeWalker(top, 5); // elements and text
    for (let n = walk.nextNode(); n; n = walk.nextNode()) one(n);
  };

  /** Keeps everything under `top` in the chosen language as it is drawn again. */
  const watch = top => {
    all(top);
    const observer = new MutationObserver(list => {
      if (!code) return;
      for (const m of list) {
        if (m.type === 'childList') m.addedNodes.forEach(n => { if (n.nodeType === 1 || n.nodeType === 3) all(n); });
        else one(m.target);
      }
    });
    observer.observe(top, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
    return () => all(top);
  };

  use('');
  return { use, tr, watch, pick, rtl: () => code === 'ar', code: () => code, codes: CODES };
}
