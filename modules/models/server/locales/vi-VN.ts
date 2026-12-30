export default {
  "models.learning.proposal.accept": "Đồng ý",
  "models.learning.proposal.enable": "Đồng ý và bật",
  "models.learning.proposal.decline": "Từ chối",
  "models.learning.proposal.weekly":
    "Lịch đề xuất vào {weekday} hằng tuần lúc 09:00 ({zone}). Bạn có thể đổi giờ trước khi bật. Chỉ chấp nhận sẽ lưu bản nháp chưa bật. Từ chối sẽ không tạo quy trình.",
  "models.learning.proposal.weeklyTime": "Mỗi {weekday} lúc {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Lưu bản nháp",
  "models.learning.proposal.enableWeekly": "Bật hằng tuần",
  "models.learning.proposal.varying": "Giờ làm việc thay đổi. Lưu bản nháp hoặc chọn thời gian trước khi bật.",
  "models.learning.proposal.manual":
    "Bản xem trước không thay đổi dữ liệu. Mỗi lần chạy thủ công có thể gửi một yêu cầu và thông báo cho người phê duyệt và người nhận bản sao. Con người quyết định.\n{paths}",
  "models.learning.proposal.preview": "Xem trước",
  "models.learning.proposal.saved": "Mở quy trình đã lưu",
  "models.learning.proposal.inactive": "Đã lưu nhưng chưa bật. Kiểm tra các bước và lịch trong Quy trình.",
  "models.learning.proposal.active": "Đã bật quy trình. Kiểm tra điều kiện kích hoạt và các bước trong Quy trình.",
  "models.learning.proposal.route": "Xem xét quy trình phê duyệt từ {count} yêu cầu",
  "models.learning.proposal.pair": "Chọn kỹ năng thủ công, lịch trình hoặc cả hai. Xác nhận từng lựa chọn.",
  "models.connect.key":
    "Nhà cung cấp đã từ chối khóa (401). Không có dữ liệu nào được lưu. Hãy kiểm tra khóa API rồi thử lại.",
  "models.connect.denied":
    "Nhà cung cấp đã từ chối quyền truy cập (403). Không có dữ liệu nào được lưu. Hãy kiểm tra xem khóa có quyền dùng mô hình này không.",
  "models.connect.limit":
    "Nhà cung cấp đang giới hạn tần suất yêu cầu (429). Không có dữ liệu nào được lưu. Hãy thử lại sau.",
  "models.connect.status":
    "Nhà cung cấp trả về mã HTTP {status}. Không có dữ liệu nào được lưu. Hãy kiểm tra địa chỉ API và quyền truy cập mô hình.",
  "models.connect.failed":
    "Không thể xác minh kết nối với mô hình. Không có dữ liệu nào được lưu. Hãy kiểm tra địa chỉ API và mạng rồi thử lại.",
  "models.connect.noChat":
    "{provider} không cung cấp mô hình trò chuyện nào. Không có dữ liệu nào được lưu. Hãy chọn nhà cung cấp khác hoặc thêm kết nối theo cách thủ công.",
  "models.connect.noAnswer":
    "{model} trả về phản hồi trống. Không có dữ liệu nào được lưu. Hãy thử nhà cung cấp khác hoặc thêm kết nối theo cách thủ công.",
  "models.feature.allOff": "Mọi mục đích sử dụng {name} đã bị tắt.",
  "models.feature.changed": "Đề xuất đã thay đổi. Hãy xem lại các tính năng AI hiện có.",
  "models.feature.noModel":
    "Chưa chọn mô hình hỗ trợ {name}. Quản trị viên có thể chọn trong Quản trị › Ứng dụng › Mô hình và chính sách AI › Tính năng.",
  "models.feature.off":
    "Tổ chức đã tắt {name}. Quản trị viên có thể bật trong Quản trị › Ứng dụng › Mô hình và chính sách AI › Tính năng.",
  "models.feature.queues":
    "Máy chủ này không chạy hàng đợi (WORKSPACE_WORKER đang tắt), trong khi các mô hình được gọi từ hàng đợi.",
  "models.feature.withheld":
    "Bản triển khai này không cung cấp {name}. Quản trị viên có thể cung cấp bằng cách bỏ {id} khỏi {setting}.",
  "models.learning.erasure.notify.body":
    "Một người đóng góp đã yêu cầu xóa dữ liệu học tập của họ trong {count, number} phiên bản đã xuất ({releases}). Các phiên bản sau sẽ loại trừ dữ liệu này. Cần huấn luyện lại các mô hình bên ngoài đã dùng dữ liệu đó.",
  "models.learning.erasure.notify.title": "Việc xóa dữ liệu học tập ảnh hưởng đến các phiên bản tập dữ liệu đã xuất",
  "models.learning.proposal.flow.body":
    "Bạn đã chạy {label} vào {weekday} trong {count, number} tuần liên tiếp. Xem xét và chấp nhận đề xuất trong Dữ liệu học tập của bạn để tạo bản nháp quy trình theo lịch.",
  "models.learning.proposal.flow.friday": "thứ Sáu",
  "models.learning.proposal.flow.monday": "thứ Hai",
  "models.learning.proposal.flow.saturday": "thứ Bảy",
  "models.learning.proposal.flow.sunday": "Chủ nhật",
  "models.learning.proposal.flow.thursday": "thứ Năm",
  "models.learning.proposal.flow.title": "Bạn tổng hợp {label} vào {weekday} hằng tuần. Tạo quy trình tự động?",
  "models.learning.proposal.flow.tuesday": "thứ Ba",
  "models.learning.proposal.flow.wednesday": "thứ Tư",
  "models.member.denied":
    "Không thể truy cập mô hình cá nhân. Hãy kiểm tra chính sách của tổ chức hoặc mở lại phần cài đặt.",
  "models.member.failed": "Không thể xác minh hoặc kết nối với mô hình cá nhân. Kiểm tra khóa và mô hình.",
  "models.provider.degraded.body":
    "Các nhà cung cấp mô hình cho {use} hiện không khả dụng. Các quy tắc thường lệ vẫn chạy mà không cần mô hình AI.",
  "models.provider.degraded.title": "Mô hình AI không khả dụng, chỉ áp dụng quy tắc",
  "models.provider.limited.body":
    "Nhà cung cấp đang giới hạn tần suất yêu cầu tới các mô hình dùng cho {use} (429). Hãy thử lại sau. Các quy trình tự động dựa trên quy tắc vẫn hoạt động.",
  "models.provider.limited.title": "Tạm thời giới hạn tần suất yêu cầu tới mô hình AI",
  "models.release.guardrail.breach.body":
    "Đã vượt ngưỡng quy định về quy trình hoặc sự chú ý nên toàn bộ đợt triển khai cho phòng ban đã được hoàn tác. Xem chi tiết trong lịch sử phát hành AI.",
  "models.release.guardrail.breach.title": "P0: Đã tự động hoàn tác bản phát hành AI {release}",
  "models.refusal.choice": "Bạn không thể chọn {model} nữa. Hãy chọn mô hình khác.",
  "models.refusal.evaluateFirst": "Hãy đánh giá mô hình này trước khi đưa lên sử dụng.",
  "models.refusal.tidy": "Tổ chức của bạn chưa bật chỉnh sửa văn bản đọc cho kiểu nhập giọng nói nào.",
  "models.learning.proposal.open": "Mở dữ liệu học của bạn",
  "models.learning.erasure.open": "Mở dữ liệu học",
  "models.release.open": "Mở các bản phát hành AI",
  "models.provider.open": "Mở các kết nối AI",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Tỷ lệ đạt ở lần đầu} overdueShare {Tỷ lệ quá hạn} discardRate {Tỷ lệ loại bỏ} cardConfirmRate {Tỷ lệ xác nhận thẻ} escalationRate {Tỷ lệ chuyển cấp P0} detailOpenRate {Tỷ lệ mở chi tiết} badFeedbackRate {Tỷ lệ đánh giá “Kém”} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (giới hạn {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Thời gian chu kỳ tính bằng phút} costPerCase {Chi phí mỗi trường hợp tính bằng USD} satisfaction {Điểm hài lòng} throughput {Số trường hợp mỗi người mỗi tuần} p0Alerts {Số cảnh báo P0 mỗi người mỗi ngày} timeToDecision {Thời gian ra quyết định tính bằng phút} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (giới hạn {limit, number})",
  "models.refusal.replayBudget":
    "Lần chạy lại này sẽ tốn khoảng {cost}, và ngân sách chạy lại của tháng này còn {left}. Quản trị viên có thể tăng ngân sách.",
};
