export default {
  "region.finding.blocked": "شروع طرح ممکن نیست: {findings}",
  "region.finding.elsewhere":
    "داده‌های این سازمان در منطقهٔ {source} و این استقرار در منطقهٔ {home} است. انتقال را از استقرار نگهدارندهٔ داده‌ها درخواست کنید.",
  "region.finding.idle": "هیچ کاری در سازمان در حال اجرا نیست.",
  "region.finding.missing":
    "منطقهٔ {target} برای نگهداری {storage} ثبت نشده است؛ موردی که سازمان در هر منطقه‌ای به آن نیاز دارد.",
  "region.finding.none": "هیچ ارائه‌دهنده‌ای محل ذخیره یا پردازش داده را اعلام نکرده است.",
  "region.finding.outside": "پس از انتقال، این ارائه‌دهندگان طبق خط‌مشی محل نگهداری داده مجاز نخواهند بود: {providers}.",
  "region.finding.policy": "خط‌مشی محل نگهداری دادهٔ سازمان، ذخیره در منطقهٔ {target} را مجاز می‌داند.",
  "region.finding.providers": "پس از انتقال، همهٔ ارائه‌دهندگان همچنان با خط‌مشی محل نگهداری داده سازگارند.",
  "region.finding.same": "سازمان از قبل در منطقهٔ {target} است.",
  "region.finding.source": "داده‌های سازمان اینجا، در منطقهٔ {source} قرار دارند.",
  "region.finding.target": "منطقهٔ {target}، {storage} را نگهداری می‌کند.",
  "region.finding.tasks":
    "{count, plural, one {# کار سازمان در حال اجراست} other {# کار سازمان در حال اجراست}}. کارها هنگام جابه‌جایی متوقف می‌شوند و پس از آن از سر گرفته می‌شوند.",
  "region.finding.transport":
    "این استقرار تک‌منطقه‌ای انتقال بین مناطق را پشتیبانی نمی‌کند. هر منطقه به یک سلول با فضای ذخیره‌سازی مستقل نیاز دارد.",
  "region.finding.unregistered": "منطقه‌ای با نام {target} ثبت نشده است. مدیر استقرار ابتدا باید آن را ثبت کند.",
  "region.operations.complete": "هر زبان رابط کاربری متن‌های خود را دارد.",
  "region.operations.fallback":
    "محیط اجرا قالب‌بندی {tags} را پشتیبانی نمی‌کند. برای اعداد و تاریخ‌ها از قالب جایگزین استفاده می‌شود. Node.js را با ICU کامل اجرا کنید.",
  "region.operations.fonts":
    "مجموعه‌قلمی در این سرور ثبت نشده است. سرور قلم‌ها و نسخه‌های چینی، ژاپنی، کره‌ای یا عربی را مدیریت نمی‌کند.",
  "region.operations.icu": "محیط اجرا قالب‌بندی هر {count, number} زبان رابط کاربری را پشتیبانی می‌کند (ICU {version}).",
  "region.operations.languages":
    "ترجمهٔ {missing, number} زبان از {count, number} زبان رابط کاربری در انتظار بازبینی است.",
  "region.operations.moves": "می‌توان سازمان‌ها را به منطقه‌ای دیگر منتقل کرد.",
  "region.operations.noMoves": "این استقرار تنها یک منطقه دارد. انتقال را می‌توان برنامه‌ریزی کرد اما نمی‌توان آغاز کرد.",
  "region.operations.none": "هیچ ماژولی ارائه‌دهنده‌ای خارج از مخازن خود فضای کاری معرفی نکرده است.",
  "region.operations.providerFailure":
    "{modules} نتوانست محل ذخیره و پردازش داده توسط ارائه‌دهندگان را مشخص کند. {reason}",
  "region.operations.providers":
    "{count, plural, one {# ارائه‌دهنده محل ذخیره و پردازش داده‌ها را اعلام کرده است.} other {# ارائه‌دهنده محل ذخیره و پردازش داده‌ها را اعلام کرده‌اند.}}",
  "region.operations.residency": "بررسی محل نگهداری داده فعال است. خط‌مشی از {keys} خوانده می‌شود.",
  "region.operations.residencyFailure":
    "بررسی محل نگهداری داده ممکن نیست، بنابراین کارهایی که داده‌های سازمان را ذخیره، پردازش یا ارسال می‌کنند متوقف می‌شوند. {reason}",
  "region.operations.timeZones": "نسخهٔ {version} پایگاه دادهٔ IANA شامل {count, number} منطقهٔ زمانی است.",
  "region.operations.unknown": "نامشخص",
  "region.operations.unknownZone":
    "نسخهٔ پایگاه دادهٔ مناطق زمانی نامشخص است، بنابراین برای زمان‌بندی از آن استفاده نمی‌شود.",
  "region.operations.zoneFailure":
    "اطلاعات مناطق زمانی قابل اعتماد نیست ({reason}). پردازش زمان‌بندی‌ها و مهلت‌های وابسته متوقف می‌شود.",
  "region.policy.home":
    "داده‌های این سازمان در منطقهٔ {region} و این استقرار در منطقهٔ {home} است. هیچ داده‌ای از آن در اینجا {action, select, store {ذخیره} other {پردازش}} نمی‌شود.",
  "region.policy.moving":
    "این سازمان در حال انتقال به منطقهٔ {region} است. تا پایان جابه‌جایی، داده‌ای ذخیره، پردازش یا ارسال نمی‌شود.",
  "region.policy.restricted":
    "{action, select, store {ذخیره} other {پردازش}} داده‌های این سازمان در منطقهٔ {region} مجاز نیست. خط‌مشی محل نگهداری داده فقط منطقهٔ خود سازمان، {own}{otherRegions, select, yes { و {permitted}} other {}} را مجاز می‌داند.",
  "region.policy.send":
    "ارسال داده‌های این سازمان به {kind, select, region {منطقهٔ {target}} other {{target}}} مجاز نیست. مقصدهای بیرونی مجاز طبق خط‌مشی: {outside, select, yes {{permitted}} other {هیچ‌کدام}}.",
  "region.policy.unavailable":
    "بررسی مکان مجاز برای {action, select, store {ذخیره} process {پردازش} other {ارسال}} داده‌های این سازمان ممکن نبود، بنابراین عملیات متوقف شد: {reason}",
  "region.policy.unknown":
    "این سازمان به منطقهٔ {region} تعلق دارد که برای این استقرار ناشناخته است. تا زمانی که متصدی منطقه را ثبت نکند، عملیاتی روی داده‌های آن انجام نمی‌شود.",
  "region.policy.unspecified": "خط‌مشی محل نگهداری داده مقصدهای ارسال را محدود می‌کند، اما مقصد مشخص نشده است.",
  "region.refusal.region": "منطقه‌ای با نام {region} وجود ندارد.",
  "region.refusal.move": "چنین انتقالی در این سازمان وجود ندارد.",
};
