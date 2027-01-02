export default {
  "region.finding.blocked": "يتعذّر بدء الخطة: {findings}",
  "region.finding.elsewhere":
    "تقع بيانات هذه المؤسسة في المنطقة {source}، بينما يعمل هذا النشر في المنطقة {home}. يجب طلب النقل من النشر الذي يحتفظ بالبيانات.",
  "region.finding.idle": "لا توجد مهام جارية في المؤسسة.",
  "region.finding.missing":
    "المنطقة {target} غير مسجّلة على أنها تدعم تخزين {storage} الذي تحتاجه المؤسسة أينما كانت بياناتها.",
  "region.finding.none": "لم يصرّح أي مزوّد خدمة بمكان تخزين البيانات أو معالجتها.",
  "region.finding.outside": "بعد النقل، لن تسمح سياسة الإقامة بمزوّدي الخدمات التاليين: {providers}.",
  "region.finding.policy": "تسمح سياسة إقامة البيانات بتخزين البيانات في المنطقة {target}.",
  "region.finding.providers": "سيظل جميع مزوّدي الخدمات الذين تستخدمهم المؤسسة ضمن سياسة الإقامة بعد النقل.",
  "region.finding.same": "تنتمي المؤسسة بالفعل إلى المنطقة {target}.",
  "region.finding.source": "بيانات المؤسسة هنا في المنطقة {source}.",
  "region.finding.target": "التخزين في المنطقة {target}: {storage}.",
  "region.finding.tasks":
    "{count, plural, zero {لا توجد مهام جارية للمؤسسة.} one {توجد مهمة واحدة جارية للمؤسسة.} two {توجد مهمتان جاريتان للمؤسسة.} few {توجد # مهام جارية للمؤسسة.} many {توجد # مهمة جارية للمؤسسة.} other {توجد # مهمة جارية للمؤسسة.}} ستتوقف مؤقتًا أثناء التبديل وتُستأنف بعده.",
  "region.finding.transport":
    "لا يدعم هذا النشر نقل البيانات إلى منطقة أخرى لأنه يعمل في منطقة واحدة. تتطلب المناطق المتعددة خلايا منفصلة، لكل منها مخازنها الخاصة.",
  "region.finding.unregistered": "المنطقة {target} غير مسجّلة. على مشرف النشر تسجيلها أولًا.",
  "region.operations.complete": "لكل لغة من لغات الواجهة نصوص خاصة بها.",
  "region.operations.fallback":
    "لا تدعم بيئة التشغيل تنسيق {tags}. تُستخدم تنسيقات بديلة للأرقام والتواريخ. شغّل Node.js مع ICU الكامل.",
  "region.operations.fonts":
    "لم تُسجّل مجموعة خطوط على هذا الخادم. ولا يدير الخطوط أو إصداراتها للصينية أو اليابانية أو الكورية أو العربية.",
  "region.operations.icu": "تنسّق بيئة التشغيل جميع لغات الواجهة البالغ عددها {count, number} بنفسها (ICU {version}).",
  "region.operations.languages": "ترجمات {missing, number} من أصل {count, number} لغة للواجهة بانتظار المراجعة.",
  "region.operations.moves": "يمكن نقل المؤسسات إلى منطقة أخرى.",
  "region.operations.noMoves": "يعمل هذا النشر في منطقة واحدة. يمكن التخطيط للنقل ولكن لا يمكن بدء تنفيذه.",
  "region.operations.none": "لم تُعلن أي وحدة عن مزوّدين خارج مخازن مساحة العمل الخاصة.",
  "region.operations.providerFailure": "تعذّر على {modules} تحديد مكان تخزين المزوّدين للبيانات ومعالجتها. {reason}",
  "region.operations.providers":
    "{count, plural, zero {لم يصرّح أي مزوّد بمكان تخزين البيانات ومعالجتها.} one {صرّح مزوّد واحد بمكان تخزين البيانات ومعالجتها.} two {صرّح مزوّدان بمكان تخزين البيانات ومعالجتها.} few {صرّح # مزوّدين بمكان تخزين البيانات ومعالجتها.} many {صرّح # مزوّدًا بمكان تخزين البيانات ومعالجتها.} other {صرّح # مزوّد بمكان تخزين البيانات ومعالجتها.}}",
  "region.operations.residency": "يستجيب فحص إقامة البيانات. تُقرأ السياسة من {keys}.",
  "region.operations.residencyFailure":
    "يتعذّر إجراء فحص إقامة البيانات، فتتوقف الأعمال التي تخزّن بيانات المؤسسة أو تعالجها أو ترسلها. {reason}",
  "region.operations.timeZones":
    "تعتمد المناطق الزمنية على الإصدار {version} من قاعدة بيانات IANA، وتضم {count, number} منطقة.",
  "region.operations.unknown": "غير معروف",
  "region.operations.unknownZone":
    "إصدار قاعدة بيانات المناطق الزمنية غير معروف هنا، لذا لا تُخطّط الجداول الزمنية وفقًا لها.",
  "region.operations.zoneFailure":
    "لا يمكن الاعتماد على المناطق الزمنية هنا ({reason}). تتوقف معالجة الجداول والمواعيد النهائية التي تعتمد عليها.",
  "region.policy.home":
    "تقع بيانات المؤسسة في المنطقة {region} وهذا النشر في {home}. لا يُسمح هنا بعملية {action, select, store {تخزين} other {معالجة}} البيانات.",
  "region.policy.moving":
    "يجري نقل المؤسسة إلى المنطقة {region}. لن تُخزّن بياناتها أو تُعالج أو تُرسل حتى اكتمال التبديل.",
  "region.policy.restricted":
    "لا يُسمح بـ{action, select, store {تخزين} other {معالجة}} بيانات هذه المؤسسة في المنطقة {region}. تسمح سياسة الإقامة بمنطقتها {own}{otherRegions, select, yes {، بالإضافة إلى {permitted}} other { ولا تسمح بأي منطقة أخرى}}.",
  "region.policy.send":
    "لا يمكن إرسال بيانات المؤسسة إلى {kind, select, region {المنطقة {target}} other {{target}}}. الوجهات الخارجية التي تسمح بها السياسة: {outside, select, yes {{permitted}} other {لا توجد}}.",
  "region.policy.unavailable":
    "تعذّر التحقّق من الأماكن المسموح فيها بعملية {action, select, store {تخزين} process {معالجة} other {إرسال}} البيانات، فتوقفت العملية. {reason}",
  "region.policy.unknown":
    "منطقة المؤسسة {region} غير معروفة لهذا النشر. لن تُجرى أي عمليات على بياناتها حتى يسجّل المشغّل المنطقة.",
  "region.policy.unspecified": "تقيّد سياسة إقامة البيانات وجهات الإرسال، ولم تُحدّد أي وجهة.",
  "region.refusal.region": "لا توجد منطقة باسم {region}.",
  "region.refusal.move": "لا توجد عملية نقل كهذه في هذه المؤسسة.",
};
