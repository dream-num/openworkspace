export default {
  "automation.breaker.openedBody":
    "پس از {failures, number} خطای پیاپی، قطع‌کنندهٔ {connection} فعال شد. اجرای گردش‌کارهای مرتبط تا بازیابی اتصال متوقف می‌ماند. مخاطب خارجی (فقط تماس دستی): {contact}.",
  "automation.breaker.openedNoContact":
    "پس از {failures, number} خطای پیاپی، قطع‌کنندهٔ {connection} فعال شد. اجرای گردش‌کارهای مرتبط تا بازیابی اتصال متوقف می‌ماند.",
  "automation.breaker.openedTitle": "قطع‌کنندهٔ اتصال خارجی فعال شد ({connection})",
  "automation.connector.poisoningAcknowledged": "ابزار علامت‌خوردهٔ MCP پس از پذیرش خطر تأیید شد ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "مدیر یافته‌های تزریق دستور ({rules}) را تأیید کرد و اجازهٔ استفاده از {tools} را در {connector} داد.",
  "automation.connector.poisoningDetected": "ابزار MCP به‌دلیل خطر تزریق دستور علامت‌گذاری شد ({connector})",
  "automation.connector.poisoningDetectedBody":
    "الگوهای تزریق دستور ({rules}) شناسایی شد. استفاده از ابزارهای {tools} در {connector} تا زمان بازبینی متوقف است.",
  "automation.datasync.schemadrift": "گردش‌کار به‌دلیل تغییر طرح‌واره موقتاً متوقف شد",
  "automation.datasync.schemadriftBody":
    "گردش‌کار «{flow}» به‌دلیل تغییر طرح‌وارهٔ مبدأ متوقف شد. پیش از ادامه، طرح‌وارهٔ جدید را بررسی و تأیید کنید.",
  "automation.notify.announcement": "اطلاعیهٔ سازمان در انتظار بازبینی شماست",
  "automation.notify.answerKept": "{app} به‌صورت خصوصی به شما پاسخ داده است",
  "automation.notify.answerKeptBody":
    "ممکن است برخی از افراد گفت‌وگو اجازهٔ دیدن این پاسخ را نداشته باشند؛ بنابراین پاسخ در صفحهٔ کار ذخیره شده است.",
  "automation.notify.review": "گردش‌کار شخصی شما در انتظار بازبینی است",
  "automation.review.announcement":
    "با نام {service} در {space} ({id}) برای {count, plural, one {# عضو فعلی} other {# عضو فعلی}} منتشر شود؟",
  "flows.missingEvent": "رویداد {event} اینجا منتشر نمی‌شود.",
  "flows.missingStep": "مرحلهٔ {step} اینجا نصب نشده یا برای گردش‌کارها در دسترس نیست.",
  "flows.restart": "مهلت ورود تمام شده یا اطلاعات ورود خوانده نمی‌شود. از تنظیمات › اتصال‌ها دوباره وارد شوید.",
  "flows.timeout": "مهلت ورود تمام شد. دوباره وارد شوید.",
  "flows.untitled": "گردش‌کار بدون عنوان",
  "automation.refusal.privateOnly":
    "سازمان شما به گردش‌کارها و عامل‌ها فقط اجازه می‌دهد از سرویس‌های روی دستگاه‌های خودش استفاده کنند و {name} جزو آن‌ها نیست.",
  "automation.refusal.region": "چیزی به {name} فرستاده نشد. {reason}",
  "automation.refusal.ownServers": "سازمان شما به افراد اجازه نمی‌دهد سرورهای MCP خودشان را اضافه یا تغییر دهند.",
  "automation.refusal.webhooksDepartment": "وب‌هوک‌های ورودی برای این بخش خاموش است.",
  "automation.refusal.webhooksOrganization": "وب‌هوک‌های ورودی برای سازمان شما خاموش است.",
  "automation.refusal.webhooksFix": "از مدیر بخواهید وب‌هوک‌های ورودی را برای سازمان یا بخش شما روشن کند.",
  "automation.refusal.privateData":
    "چیزی به {name} فرستاده نشد. سازمان شما این داده‌ها را روی سرورهای خودش نگه می‌دارد: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {پیام‌ها} documents {سندها} recordings {موارد ضبط‌شده} typed {متنی که افراد برای دستیار می‌نویسند} files {فایل‌ها} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "سازمان شما به اتصال‌های شخصی اجازهٔ نوشتن در خارج از فضای کاری را نمی‌دهد. چیزی از طریق «{name}» فرستاده نشد.",
  "automation.refusal.personalWriteApproval":
    "فرستادن داده به خارج از فضای کاری از طریق «{name}» هر بار به تأیید شما نیاز دارد.",
  "automation.refusal.personalWriteEnded": "چیزی از طریق «{name}» فرستاده نشد. درخواست تأیید رد شده یا دیگر باز نیست.",
  "automation.request.personalWrite.title": "داده از طریق «{name}» فرستاده شود؟",
  "automation.request.personalWrite.message":
    "اتصال شخصی شما «{name}» قرار است داده را به خارج از فضای کاری، به {address}، بفرستد.",
};
