export default {
  "notifications.digest.account": "{count, plural, other {Đã gom # mục thông tin hoặc đã thu gọn}}.",
  "notifications.notice.delivery.upgrade":
    "Đã dừng gửi trong quá trình nâng cấp vì không xác minh được danh sách người nhận ban đầu. Hãy kiểm tra xem ai đã nhận thông báo trước khi gửi lại.",
  "notifications.notice.delivery.audience": "Danh sách người nhận đã thay đổi. Hãy kiểm tra lại thông báo.",
  "notifications.notice.delivery.author": "Tác giả không còn quyền gửi thông báo.",
  "notifications.notice.delivery.cancelled": "Đã hủy gửi.",
  "notifications.notice.delivery.stopped": "Đã dừng gửi. Hãy kiểm tra quyền và thông báo trước khi thử lại.",
  "notifications.request.fileReview": "{who} đề nghị bạn phê duyệt tệp “{name}” (phiên bản {version})",
  "notifications.request.review": "{who} đã yêu cầu xem xét “{name}”",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Đã bàn giao: {title}",
  "notifications.call.missed": "Cuộc gọi nhỡ từ {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "{actor} đang gọi cho bạn",
  "notifications.chat.title":
    "{reason, select, direct {{actor} đã gửi tin nhắn cho bạn} mention {{actor} đã nhắc đến bạn trong Trò chuyện} thread {{actor} đã trả lời trong chuỗi tin nhắn bạn theo dõi} other {{actor} đã đăng tin nhắn}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Tin nhắn trực tiếp mới} mention {Bạn được nhắc đến trong Trò chuyện} thread {Có phản hồi mới trong chuỗi tin nhắn bạn theo dõi} other {Tin nhắn mới trong Trò chuyện}}",
  "notifications.commentAdded": "{actor} đã bình luận về tệp bạn theo dõi",
  "notifications.commentReply": "{actor} đã trả lời bình luận của bạn",
  "notifications.delegateNeedsAccess": "Chọn đồng nghiệp có quyền xử lý mục này.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Bản tổng hợp mục cần chú ý ({count})",
  "notifications.documentEdited": "{actor} đã chỉnh sửa tệp bạn theo dõi",
  "notifications.fileShared": "{actor} đã chia sẻ tệp hoặc thư mục với bạn",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Bạn nhận được email này theo cài đặt của không gian làm việc. Bạn có thể thay đổi tùy chọn trong mục Thông báo.",
  "notifications.mail.open": "Mở: {link}",
  "notifications.mention.hidden": "Bạn chưa thể mở nội dung nhắc đến mình. Hãy đề nghị {actor} chia sẻ với bạn.",
  "notifications.mention.title":
    "{where, select, comment {{actor} đã nhắc đến bạn trong bình luận} message {{actor} đã nhắc đến bạn trong tin nhắn} todo {{actor} đã nhắc đến bạn trong việc cần làm} other {{actor} đã nhắc đến bạn}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Chưa có địa chỉ người gửi. Hãy xác minh tên miền của tổ chức hoặc đặt địa chỉ người gửi.",
  "notifications.outbound.problem.host": "Chưa đặt máy chủ chuyển tiếp SMTP.",
  "notifications.outbound.problem.notReady": "Máy chủ thư của tổ chức chưa sẵn sàng.",
  "notifications.outbound.problem.off":
    "Chưa chọn cách gửi. Hãy chọn máy chủ thư của tổ chức hoặc máy chủ chuyển tiếp SMTP.",
  "notifications.outbound.problem.password": "Chưa đặt mật khẩu cho máy chủ chuyển tiếp SMTP.",
  "notifications.outbound.problem.tls":
    "Không có TLS thì chỉ dùng được máy chủ chuyển tiếp cục bộ. Chọn STARTTLS hoặc TLS.",
  "notifications.outbound.problem.unavailable":
    "Chưa có ứng dụng nào cung cấp máy chủ thư riêng cho không gian làm việc. Hãy chọn máy chủ chuyển tiếp SMTP.",
  "notifications.outbound.test.subject": "Thư thử nghiệm từ {organization}",
  "notifications.outbound.test.text":
    "Thư này được gửi để kiểm tra cách không gian làm việc của {organization} gửi thư. Thư đi từ {from} {route, select, server {qua máy chủ thư riêng của tổ chức} other {qua máy chủ chuyển tiếp SMTP {host}}}.\n\nNếu bạn nhận được thư này, lời mời, email thông báo và thông báo chung của không gian làm việc cũng sẽ đến tay mọi người theo cách tương tự. Bạn không cần làm gì thêm.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {{who} yêu cầu bạn xác nhận hành động} access {{named, select, yes {{who} yêu cầu quyền truy cập vào {name}} other {{who} yêu cầu quyền truy cập tệp}}} grant {{who} đề nghị bạn cấp quyền} exception {{who} xin ngoại lệ cho quy tắc} other {{who} đề nghị bạn quyết định}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Bạn đã có quyền truy cập vào {name}} other {Yêu cầu truy cập của bạn đã được phê duyệt}}} other {Yêu cầu của bạn đã được phê duyệt}}} declined {Yêu cầu của bạn đã bị từ chối} lapsed {Yêu cầu đã hết hạn vì không ai đưa ra quyết định kịp thời} cancelled {Yêu cầu của bạn đã được rút lại} other {Yêu cầu của bạn đã kết thúc}}",
  "notifications.request.reason": "Lý do: {text}",
  "notifications.someone": "Ai đó",
  "notifications.test.body": "Đã gửi lúc {time}. Nếu bạn thấy thông báo này thì thiết bị đã được thiết lập.",
  "notifications.test.title": "Thông báo thử nghiệm",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Không có thông tin chi tiết về thông báo.",
  "notifications.attention.reason.delegated": "Bạn đang xử lý thay một đồng nghiệp vắng mặt.",
  "notifications.attention.reason.delegatedWith": "Bạn đang xử lý thay một đồng nghiệp vắng mặt. {reason}",
  "notifications.attention.reason.handedOver": "{person} đã bàn giao cho bạn.",
  "notifications.attention.reason.handedOverNote": "{person} đã bàn giao cho bạn: {note}",
  "notifications.attention.reason.escalated": "Không ai xử lý việc này trong vòng {minutes, plural, other {# phút}}.",
};
