export default {
  "automation.breaker.openedBody":
    "Cơ chế ngắt của {connection} đã kích hoạt sau {failures, number} lần lỗi liên tiếp. Các lượt chạy bị ảnh hưởng sẽ tạm dừng cho đến khi kết nối khôi phục. Đầu mối bên ngoài (chỉ liên hệ thủ công): {contact}.",
  "automation.breaker.openedNoContact":
    "Cơ chế ngắt của {connection} đã kích hoạt sau {failures, number} lần lỗi liên tiếp. Các lượt chạy bị ảnh hưởng sẽ tạm dừng cho đến khi kết nối khôi phục.",
  "automation.breaker.openedTitle": "Đã kích hoạt cơ chế ngắt kết nối ngoài ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Đã phê duyệt công cụ MCP bị gắn cờ sau khi xác nhận rủi ro ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Quản trị viên đã xác nhận dấu hiệu chèn câu lệnh ({rules}) và cho phép sử dụng {tools} trên {connector}.",
  "automation.connector.poisoningDetected": "Công cụ MCP bị gắn cờ do nguy cơ chèn câu lệnh ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Đã phát hiện dấu hiệu chèn câu lệnh ({rules}). Tạm ngừng sử dụng {tools} trên {connector} để chờ xem xét.",
  "automation.datasync.schemadrift": "Đã tạm dừng luồng do thay đổi lược đồ",
  "automation.datasync.schemadriftBody":
    "Đã tạm dừng {flow} do lược đồ nguồn thay đổi. Hãy xem xét và xác nhận lược đồ mới trước khi tiếp tục.",
  "automation.notify.announcement": "Thông báo của tổ chức đang chờ bạn xem xét",
  "automation.notify.answerKept": "{app} đã trả lời riêng cho bạn",
  "automation.notify.answerKeptBody":
    "Một số người trong cuộc trò chuyện có thể không xem được câu trả lời nên câu trả lời đã được lưu trên trang nhiệm vụ.",
  "automation.notify.review": "Luồng cá nhân của bạn đang chờ bạn xem xét",
  "automation.review.announcement":
    "Đăng với tư cách {service} trong {space} ({id}) cho {count, plural, other {# thành viên hiện tại}}?",
  "flows.missingEvent": "Sự kiện {event} không được phát hành tại đây.",
  "flows.missingStep": "{step} chưa được cài đặt hoặc không khả dụng cho luồng tại đây.",
  "flows.restart":
    "Đã hết thời gian đăng nhập hoặc không đọc được thông tin đăng nhập. Hãy thử lại trong Cài đặt › Kết nối.",
  "flows.timeout": "Đã hết thời gian đăng nhập. Hãy đăng nhập lại.",
  "flows.untitled": "Luồng chưa có tiêu đề",
  "automation.refusal.privateOnly":
    "Tổ chức của bạn chỉ cho phép luồng và tác nhân dùng dịch vụ trên máy của tổ chức, và {name} không nằm trong số đó.",
  "automation.refusal.region": "Không có dữ liệu nào được gửi đến {name}. {reason}",
  "automation.refusal.ownServers": "Tổ chức của bạn không cho phép thêm hoặc thay đổi máy chủ MCP cá nhân.",
  "automation.refusal.webhooksDepartment": "Webhook đến đã bị tắt cho phòng ban này.",
  "automation.refusal.webhooksOrganization": "Webhook đến đã bị tắt cho tổ chức của bạn.",
  "automation.refusal.webhooksFix": "Hãy nhờ quản trị viên bật webhook đến cho tổ chức hoặc phòng ban của bạn.",
  "automation.refusal.privateData":
    "Không có dữ liệu nào được gửi đến {name}. Tổ chức của bạn lưu giữ các loại dữ liệu này trên máy chủ riêng: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {tin nhắn} documents {tài liệu} recordings {bản ghi} typed {văn bản nhập cho trợ lý} files {tệp} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Tổ chức của bạn không cho phép kết nối cá nhân ghi ra ngoài không gian làm việc. Không có dữ liệu nào được gửi qua “{name}”.",
  "automation.refusal.personalWriteApproval":
    "Việc gửi dữ liệu ra ngoài không gian làm việc qua “{name}” cần bạn phê duyệt mỗi lần.",
  "automation.refusal.personalWriteEnded":
    "Không có dữ liệu nào được gửi qua “{name}”. Yêu cầu phê duyệt đã bị từ chối hoặc không còn hiệu lực.",
  "automation.request.personalWrite.title": "Gửi dữ liệu qua “{name}”?",
  "automation.request.personalWrite.message":
    "Kết nối cá nhân “{name}” của bạn sẽ gửi dữ liệu ra ngoài không gian làm việc, đến {address}.",
};
