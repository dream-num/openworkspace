export default {
  "models.learning.proposal.accept": "پذیرش",
  "models.learning.proposal.enable": "پذیرش و فعال‌سازی",
  "models.learning.proposal.decline": "رد",
  "models.learning.proposal.weekly":
    "پیشنهاد می‌کنیم هر {weekday} ساعت ۰۹:۰۰ ({zone}) اجرا شود. پیش از فعال‌سازی می‌توانید زمان را در پیشنهادهای کاری خود تغییر دهید. «پذیرش و فعال‌سازی» از زمان انتخابی شما استفاده می‌کند. «پذیرش» یک پیش‌نویس غیرفعال برای استفادهٔ بعدی در «گردش‌کارها» ذخیره می‌کند. «رد» هیچ گردش‌کاری نمی‌سازد.",
  "models.learning.proposal.weeklyTime": "هر {weekday} ساعت {time} ({zone}).",
  "models.learning.proposal.saveDraft": "ذخیرهٔ پیش‌نویس",
  "models.learning.proposal.enableWeekly": "فعال‌سازی هفتگی",
  "models.learning.proposal.varying":
    "ساعت اجرا متغیر است. اکنون پیش‌نویس را ذخیره کنید یا پیش از فعال‌سازی زمانی را انتخاب کنید.",
  "models.learning.proposal.manual":
    "پیش‌نمایش چیزی را تغییر نمی‌دهد. در هر اجرای دستی حداکثر یک درخواست ارسال می‌شود و بررسی‌کنندگان و گیرندگان رونوشت مطلع می‌شوند. تصمیم‌گیری با افراد است.\n{paths}",
  "models.learning.proposal.preview": "پیش‌نمایش",
  "models.learning.proposal.saved": "باز کردن گردش‌کار ذخیره‌شده",
  "models.learning.proposal.inactive": "بدون فعال‌سازی ذخیره شد. مراحل و زمان‌بندی را در گردش‌کارها بررسی کنید.",
  "models.learning.proposal.active": "گردش‌کار فعال شد. محرک و مراحل آن را در گردش‌کارها بررسی کنید.",
  "models.learning.proposal.route": "مسیرهای تأیید به‌دست‌آمده از {count} درخواست را بررسی کنید",
  "models.learning.proposal.pair": "مهارت دستی، زمان‌بندی یا هر دو را انتخاب و جداگانه تأیید کنید.",
  "models.connect.key": "ارائه‌دهنده کلید را رد کرد (401). چیزی ذخیره نشد. کلید API را بررسی و دوباره تلاش کنید.",
  "models.connect.denied":
    "ارائه‌دهنده اجازهٔ دسترسی نداد (403). چیزی ذخیره نشد. بررسی کنید که کلید مجوز استفاده از این مدل را داشته باشد.",
  "models.connect.limit": "ارائه‌دهنده نرخ درخواست‌ها را محدود کرده است (429). چیزی ذخیره نشد. بعداً دوباره تلاش کنید.",
  "models.connect.status":
    "ارائه‌دهنده کد HTTP {status} را برگرداند. چیزی ذخیره نشد. نشانی API و دسترسی به مدل را بررسی کنید.",
  "models.connect.failed": "اتصال به مدل تأیید نشد. چیزی ذخیره نشد. نشانی API و شبکه را بررسی و دوباره تلاش کنید.",
  "models.connect.noChat":
    "{provider} مدلی برای گفتگو ارائه نکرد. چیزی ذخیره نشد. ارائه‌دهندهٔ دیگری انتخاب کنید یا اتصال را دستی اضافه کنید.",
  "models.connect.noAnswer":
    "پاسخ {model} خالی بود. چیزی ذخیره نشد. ارائه‌دهندهٔ دیگری را امتحان کنید یا اتصال را دستی اضافه کنید.",
  "models.feature.allOff": "همهٔ کاربردهای {name} غیرفعال شده‌اند.",
  "models.feature.changed": "پیشنهادها تغییر کرده‌اند. قابلیت‌های هوش مصنوعی موجود را دوباره بررسی کنید.",
  "models.feature.noModel":
    "مدلی که از «{name}» پشتیبانی کند انتخاب نشده است. مدیر می‌تواند در «مدیریت › برنامه‌ها › مدل‌ها و خط‌مشی‌های هوش مصنوعی › قابلیت‌ها» مدلی انتخاب کند.",
  "models.feature.off":
    "قابلیت «{name}» در سازمان شما غیرفعال است. مدیر می‌تواند آن را در «مدیریت › برنامه‌ها › مدل‌ها و خط‌مشی‌های هوش مصنوعی › قابلیت‌ها» فعال کند.",
  "models.feature.queues":
    "این سرور صف‌ها را اجرا نمی‌کند (WORKSPACE_WORKER خاموش است) و مدل‌ها از همین صف‌ها فراخوانی می‌شوند.",
  "models.feature.withheld":
    "در این استقرار «{name}» ارائه نمی‌شود. مدیران می‌توانند با حذف {id} از {setting} آن را ارائه کنند.",
  "models.learning.erasure.notify.body":
    "یکی از مشارکت‌کنندگان درخواست حذف داده‌های یادگیری خود را داده است که در {count, plural, other {# نسخهٔ صادرشده}} ({releases}) آمده‌اند. این داده‌ها در نسخه‌های بعدی لحاظ نمی‌شوند و مدل‌های خارجی آموزش‌دیده با آن‌ها باید دوباره آموزش ببینند.",
  "models.learning.erasure.notify.title": "حذف داده‌های یادگیری بر نسخه‌های صادرشدهٔ مجموعه‌داده‌ها تأثیر می‌گذارد",
  "models.learning.proposal.flow.body":
    "«{label}» به مدت {count, number} هفتهٔ متوالی هر {weekday} اجرا شده است. برای ایجاد پیش‌نویس گردش‌کار زمان‌بندی‌شده، پیشنهاد را در «داده‌های یادگیری شما» بررسی و تأیید کنید.",
  "models.learning.proposal.flow.friday": "جمعه",
  "models.learning.proposal.flow.monday": "دوشنبه",
  "models.learning.proposal.flow.saturday": "شنبه",
  "models.learning.proposal.flow.sunday": "یکشنبه",
  "models.learning.proposal.flow.thursday": "پنج‌شنبه",
  "models.learning.proposal.flow.title": "هر {weekday} «{label}» را آماده می‌کنید. به گردش‌کار تبدیل شود؟",
  "models.learning.proposal.flow.tuesday": "سه‌شنبه",
  "models.learning.proposal.flow.wednesday": "چهارشنبه",
  "models.member.denied": "دسترسی به مدل شخصی ممکن نیست. خط‌مشی سازمان را بررسی کنید یا تنظیمات را دوباره باز کنید.",
  "models.member.failed": "تأیید یا اتصال به مدل شخصی ممکن نشد. کلید و مدل را بررسی کنید.",
  "models.provider.degraded.body":
    "ارائه‌دهندگان مدل برای {use} در حال حاضر در دسترس نیستند. قواعد معمول بدون مدل‌های هوش مصنوعی همچنان اجرا می‌شوند.",
  "models.provider.degraded.title": "مدل هوش مصنوعی در دسترس نیست — تغییر به حالت فقط قواعد",
  "models.provider.limited.body":
    "مدل‌های {use} با محدودیت نرخ درخواست ارائه‌دهنده (429) روبه‌رو شده‌اند. بعداً دوباره تلاش کنید. قواعد معمول بدون مدل‌های هوش مصنوعی همچنان اجرا می‌شوند.",
  "models.provider.limited.title": "نرخ درخواست به مدل هوش مصنوعی موقتاً محدود شده است",
  "models.release.guardrail.breach.body":
    "به‌دلیل نقض قاعدهٔ محافظتی فرایند یا توجه، استقرار در بخش در یک مرحله بازگردانی شد. برای جزئیات، سابقهٔ نسخه‌های هوش مصنوعی را ببینید.",
  "models.release.guardrail.breach.title": "P0: نسخهٔ هوش مصنوعی {release} به‌طور خودکار بازگردانی شد",
  "models.refusal.choice": "دیگر نمی‌توانید {model} را انتخاب کنید. مدل دیگری برگزینید.",
  "models.refusal.evaluateFirst": "پیش از ارتقای این مدل، آن را ارزیابی کنید.",
  "models.refusal.tidy": "سازمان شما پالایش متن دیکته‌شده را برای هیچ ورودی صوتی‌ای فعال نکرده است.",
  "models.learning.proposal.open": "باز کردن داده‌های یادگیری شما",
  "models.learning.erasure.open": "باز کردن داده‌های یادگیری",
  "models.release.open": "باز کردن نسخه‌های هوش مصنوعی",
  "models.provider.open": "باز کردن اتصال‌های هوش مصنوعی",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {نرخ موفقیت در بار اول} overdueShare {نسبت تأخیر} discardRate {نرخ کنارگذاری} cardConfirmRate {نرخ تأیید کارت} escalationRate {نرخ ارجاع P0} detailOpenRate {نرخ باز کردن جزئیات} badFeedbackRate {نرخ بازخورد «بد»} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (حد {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {زمان چرخه به دقیقه} costPerCase {هزینهٔ هر مورد به دلار آمریکا} satisfaction {امتیاز رضایت} throughput {موارد هر نفر در هفته} p0Alerts {هشدارهای P0 هر نفر در روز} timeToDecision {زمان تا تصمیم‌گیری به دقیقه} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (حد {limit, number})",
  "models.refusal.replayBudget":
    "هزینهٔ این بازاجرا حدود {cost} است و از بودجهٔ بازاجرای این ماه {left} باقی مانده است. مدیر می‌تواند بودجه را افزایش دهد.",
};
