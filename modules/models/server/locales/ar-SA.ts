export default {
  "models.learning.proposal.accept": "قبول",
  "models.learning.proposal.enable": "قبول وتفعيل",
  "models.learning.proposal.decline": "رفض",
  "models.learning.proposal.weekly":
    "الموعد الأسبوعي المقترح {weekday} الساعة 09:00 ({zone}). يمكنك تعديل الوقت قبل التفعيل. القبول وحده يحفظ مسودة غير نشطة. الرفض لا ينشئ تدفقًا.",
  "models.learning.proposal.weeklyTime": "كل {weekday} الساعة {time} ({zone}).",
  "models.learning.proposal.saveDraft": "حفظ مسودة",
  "models.learning.proposal.enableWeekly": "تفعيل أسبوعي",
  "models.learning.proposal.varying": "أوقات العمل متغيرة. احفظ مسودة أو اختر الوقت قبل التفعيل.",
  "models.learning.proposal.manual":
    "لا تغيّر المعاينة شيئًا. يمكن لكل تشغيل يدوي إرسال طلب واحد وإخطار الموافقين ومستلمي النسخ. يتخذ الأشخاص جميع القرارات.\n{paths}",
  "models.learning.proposal.preview": "معاينة",
  "models.learning.proposal.saved": "فتح سير العمل المحفوظ",
  "models.learning.proposal.inactive": "تم الحفظ دون تفعيل. راجع الخطوات والجدول في سير العمل.",
  "models.learning.proposal.active": "تم تفعيل سير العمل. راجع المشغّل والخطوات في سير العمل.",
  "models.learning.proposal.route": "راجع مسارات الموافقة من {count} طلبات",
  "models.learning.proposal.pair": "اختر مهارة يدوية أو جدولا أو كليهما وأكّد كل اختيار.",
  "models.connect.key": "رفض مقدّم الخدمة المفتاح (401). لم يُحفظ أي شيء. تحقّق من مفتاح API وحاول مجددًا.",
  "models.connect.denied": "رفض مقدّم الخدمة الوصول (403). لم يُحفظ أي شيء. تحقّق من أن المفتاح يتيح استخدام هذا النموذج.",
  "models.connect.limit": "يحدّ مقدّم الخدمة من معدّل الطلبات (429). لم يُحفظ أي شيء. حاول لاحقًا.",
  "models.connect.status":
    "أعاد مقدّم الخدمة الرمز HTTP {status}. لم يُحفظ أي شيء. تحقّق من عنوان API وأذونات الوصول إلى النموذج.",
  "models.connect.failed": "تعذّر التحقق من الاتصال بالنموذج. لم يُحفظ أي شيء. تحقّق من عنوان API والشبكة ثم حاول مجددًا.",
  "models.connect.noChat":
    "لم يوفّر {provider} أي نموذج للدردشة. لم يُحفظ أي شيء. اختر مقدّم خدمة آخر أو أضف الاتصال يدويًا.",
  "models.connect.noAnswer": "أعاد {model} ردًا فارغًا. لم يُحفظ أي شيء. جرّب مقدّم خدمة آخر أو أضف الاتصال يدويًا.",
  "models.feature.allOff": "جميع استخدامات {name} معطّلة.",
  "models.feature.changed": "تغيّرت الاقتراحات. راجع ميزات الذكاء الاصطناعي المتاحة مجددًا.",
  "models.feature.noModel":
    "لم يُحدّد نموذج يدعم «{name}». يمكن للمشرف اختيار نموذج من الإدارة › التطبيقات › نماذج الذكاء الاصطناعي وسياساته › الميزات.",
  "models.feature.off":
    "ميزة «{name}» متوقفة في مؤسستك. يمكن للمشرف تفعيلها من الإدارة › التطبيقات › نماذج الذكاء الاصطناعي وسياساته › الميزات.",
  "models.feature.queues": "لا يشغّل هذا الخادم قوائم الانتظار (WORKSPACE_WORKER متوقف)، ومنها تُستدعى النماذج.",
  "models.feature.withheld": "لا يوفّر هذا النشر ميزة «{name}». يمكن للمشرفين إتاحتها بإزالة {id} من {setting}.",
  "models.learning.erasure.notify.body":
    "طلب أحد المساهمين حذف بيانات التعلّم الخاصة به. عدد الإصدارات المصدّرة المتأثرة: {count, number} ({releases}). ستُستبعد هذه البيانات من الإصدارات القادمة، ويجب إعادة تدريب النماذج الخارجية التي تدرّبت عليها.",
  "models.learning.erasure.notify.title": "يؤثر حذف بيانات التعلّم في إصدارات مجموعات البيانات المصدّرة",
  "models.learning.proposal.flow.body":
    "تكرّر تشغيل «{label}» كل يوم {weekday} لعدة أسابيع متتالية عددها {count, number}. راجع الاقتراح واقبله في «بيانات التعلّم الخاصة بك» لإنشاء مسودة سير عمل مجدول.",
  "models.learning.proposal.flow.friday": "الجمعة",
  "models.learning.proposal.flow.monday": "الاثنين",
  "models.learning.proposal.flow.saturday": "السبت",
  "models.learning.proposal.flow.sunday": "الأحد",
  "models.learning.proposal.flow.thursday": "الخميس",
  "models.learning.proposal.flow.title": "تُعدّ «{label}» كل يوم {weekday}. هل تريد إنشاء سير عمل؟",
  "models.learning.proposal.flow.tuesday": "الثلاثاء",
  "models.learning.proposal.flow.wednesday": "الأربعاء",
  "models.member.denied": "يتعذّر الوصول إلى النموذج الشخصي. راجع سياسة مؤسستك أو افتح الإعدادات مجددًا.",
  "models.member.failed": "تعذّر التحقق من النموذج الشخصي أو الاتصال به. تحقّق من المفتاح والنموذج.",
  "models.provider.degraded.body":
    "مزوّدو النماذج لاستخدام {use} غير متاحين حاليًا. يستمر تطبيق القواعد المعتادة من دون نماذج الذكاء الاصطناعي.",
  "models.provider.degraded.title": "نموذج الذكاء الاصطناعي غير متاح، لذا تُطبَّق القواعد فقط",
  "models.provider.limited.body":
    "يحدّ مزوّد الخدمة من معدل الطلبات إلى النماذج المستخدمة في {use} (429). يُرجى المحاولة لاحقًا. تستمر عمليات الأتمتة المستندة إلى القواعد في العمل.",
  "models.provider.limited.title": "تقييد مؤقت لمعدل الطلبات إلى نموذج الذكاء الاصطناعي",
  "models.release.guardrail.breach.body":
    "تم تجاوز أحد حدود العملية أو الانتباه، فتراجع النظام عن نشر الإصدار في القسم بخطوة واحدة. راجع سجل إصدارات الذكاء الاصطناعي للاطّلاع على التفاصيل.",
  "models.release.guardrail.breach.title": "P0: تم التراجع تلقائيًا عن إصدار الذكاء الاصطناعي {release}",
  "models.refusal.choice": "لم يعد بإمكانك اختيار {model}. اختر نموذجًا آخر.",
  "models.refusal.evaluateFirst": "قيّم هذا النموذج قبل ترقيته.",
  "models.refusal.tidy": "لم تُفعّل مؤسستك تنقيح النص المُملى لأي إدخال صوتي.",
  "models.learning.proposal.open": "فتح بيانات التعلّم الخاصة بك",
  "models.learning.erasure.open": "فتح بيانات التعلّم",
  "models.release.open": "فتح إصدارات الذكاء الاصطناعي",
  "models.provider.open": "فتح اتصالات الذكاء الاصطناعي",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {معدّل النجاح من المحاولة الأولى} overdueShare {نسبة التأخّر} discardRate {معدّل الاستبعاد} cardConfirmRate {معدّل تأكيد البطاقات} escalationRate {معدّل تصعيد P0} detailOpenRate {معدّل فتح التفاصيل} badFeedbackRate {نسبة تقييم «سيئ»} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (الحد {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {مدة الدورة بالدقائق} costPerCase {التكلفة لكل حالة بالدولار الأمريكي} satisfaction {درجة الرضا} throughput {الحالات لكل شخص أسبوعيًا} p0Alerts {تنبيهات P0 لكل شخص يوميًا} timeToDecision {وقت اتخاذ القرار بالدقائق} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (الحد {limit, number})",
  "models.refusal.replayBudget":
    "ستكلّف إعادة التشغيل هذه نحو {cost}، والمتبقّي من ميزانية إعادة التشغيل لهذا الشهر {left}. يمكن للمسؤول زيادة الميزانية.",
};
