export default {
  "automation.breaker.openedBody":
    "تم تفعيل قاطع الاتصال {connection} بعد إخفاقات متتالية عددها {failures, number}. تتوقف عمليات التشغيل المتأثرة حتى عودة الاتصال. جهة الاتصال الخارجية (للتواصل اليدوي فقط): {contact}.",
  "automation.breaker.openedNoContact":
    "تم تفعيل قاطع الاتصال {connection} بعد إخفاقات متتالية عددها {failures, number}. تتوقف عمليات التشغيل المتأثرة حتى عودة الاتصال.",
  "automation.breaker.openedTitle": "تم تفعيل قاطع الاتصال الخارجي ({connection})",
  "automation.connector.poisoningAcknowledged": "تم اعتماد أداة MCP المُبلّغ عنها بعد الإقرار بالمخاطر ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "أقرّ أحد المشرفين بنتائج رصد حقن التعليمات ({rules}) وسمح باستخدام {tools} في {connector}.",
  "automation.connector.poisoningDetected": "تم الإبلاغ عن أداة MCP لخطر حقن التعليمات ({connector})",
  "automation.connector.poisoningDetectedBody":
    "تم رصد أنماط لحقن التعليمات ({rules})، فتوقّف استخدام الأدوات {tools} في {connector} بانتظار المراجعة.",
  "automation.datasync.schemadrift": "تم إيقاف مسار العمل مؤقتًا بسبب تغيير المخطط",
  "automation.datasync.schemadriftBody":
    "تم إيقاف «{flow}» مؤقتًا بسبب تغيير مخطط المصدر. راجع المخطط الجديد وأكّده قبل الاستئناف.",
  "automation.notify.announcement": "هناك إعلان من مؤسستك بانتظار مراجعتك",
  "automation.notify.answerKept": "ردّ عليك {app} بشكل خاص",
  "automation.notify.answerKeptBody":
    "قد لا يتمكن بعض المشاركين في المحادثة من رؤية هذه الإجابة، لذا حُفظت في صفحة المهمة.",
  "automation.notify.review": "مسار عملك الشخصي بانتظار مراجعتك",
  "automation.review.announcement":
    "هل تريد النشر باسم {service} في «{space}» ({id}) {count, plural, zero {دون أعضاء حاليين} one {لعضو حالي واحد} two {لعضوين حاليين} few {لـ # أعضاء حاليين} many {لـ # عضوًا حاليًا} other {لـ # عضو حالي}}؟",
  "flows.missingEvent": "الحدث {event} غير منشور هنا.",
  "flows.missingStep": "الخطوة {step} غير مثبّتة أو غير متاحة لمسارات العمل هنا.",
  "flows.restart": "انتهت مهلة تسجيل الدخول أو تعذّرت قراءة بياناته. أعد المحاولة من الإعدادات › الاتصالات.",
  "flows.timeout": "انتهت مهلة تسجيل الدخول. سجّل الدخول مجددًا.",
  "flows.untitled": "مسار عمل بلا عنوان",
  "automation.refusal.privateOnly":
    "تسمح مؤسستك لمسارات العمل والوكلاء باستخدام الخدمات الموجودة على أجهزتها فقط، و{name} ليست منها.",
  "automation.refusal.region": "لم يُرسَل أي شيء إلى {name}. {reason}",
  "automation.refusal.ownServers": "لا تسمح مؤسستك للأشخاص بإضافة خوادم MCP خاصة بهم أو تغييرها.",
  "automation.refusal.webhooksDepartment": "طلبات Webhook الواردة متوقّفة لهذا القسم.",
  "automation.refusal.webhooksOrganization": "طلبات Webhook الواردة متوقّفة لمؤسستك.",
  "automation.refusal.webhooksFix": "اطلب من المشرف تفعيل طلبات Webhook الواردة لمؤسستك أو قسمك.",
  "automation.refusal.privateData": "لم يُرسَل أي شيء إلى {name}. تحتفظ مؤسستك بهذه البيانات على خوادمها: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {الرسائل} documents {المستندات} recordings {التسجيلات} typed {النصوص المكتوبة للمساعد} files {الملفات} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "لا تسمح مؤسستك للاتصالات الشخصية بالكتابة خارج مساحة العمل. لم يُرسَل أي شيء عبر «{name}».",
  "automation.refusal.personalWriteApproval": "يتطلّب إرسال البيانات خارج مساحة العمل عبر «{name}» موافقتك في كل مرة.",
  "automation.refusal.personalWriteEnded": "لم يُرسَل أي شيء عبر «{name}». رُفض طلب الموافقة أو لم يعد مفتوحًا.",
  "automation.request.personalWrite.title": "هل تريد إرسال البيانات عبر «{name}»؟",
  "automation.request.personalWrite.message": "سيرسل اتصالك الشخصي «{name}» بيانات خارج مساحة العمل، إلى {address}.",
};
