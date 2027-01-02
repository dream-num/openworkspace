export default {
  "rtc.invite.meeting": "Bạn chỉ có thể gọi khi cuộc họp đang diễn ra.",
  "rtc.invite.present": "Người này đã ở trong cuộc họp hoặc đang chờ tham gia.",
  "rtc.hearing.media": "Không gian làm việc này chưa có dịch vụ đa phương tiện nên cuộc gọi không có âm thanh.",
  "rtc.hearing.transcription":
    "Phụ đề trực tiếp và tính năng nghe trong phòng cần mô-đun chép lời, nhưng không gian làm việc này chưa chạy mô-đun đó.",
  "rtc.hearing.voice":
    "Không gian làm việc này chưa có dịch vụ thoại cho cuộc gọi. Không nghe được âm thanh cuộc gọi. Quản trị viên cần đặt địa chỉ và khóa bí mật cho dịch vụ.",
  "rtc.media.forbidden":
    "Tổ chức của bạn không cho phép xử lý dữ liệu ở {region}. Cuộc gọi tiếp tục mà không có âm thanh hay hình ảnh.",
  "rtc.media.incomplete":
    "Dịch vụ đa phương tiện chưa được thiết lập đầy đủ. Quản trị viên có thể xem mục còn thiếu trong Quản trị › Ứng dụng › Cuộc gọi.",
  "rtc.media.missing":
    "Chưa thiết lập dịch vụ đa phương tiện. Cuộc gọi vẫn đổ chuông và có thể tham gia nhưng không có âm thanh hay hình ảnh.",
  "rtc.media.restricted":
    "Chính sách khu vực dữ liệu hiện tại không cho phép xử lý nội dung đa phương tiện. Cuộc gọi tiếp tục mà không có âm thanh hay hình ảnh.",
  "rtc.media.unavailable": "Không có máy chủ đa phương tiện nào đang hoạt động để phục vụ cuộc gọi mới.",
  "rtc.media.undeclared":
    "Chưa khai báo khu vực của dịch vụ đa phương tiện và tổ chức của bạn giới hạn nơi xử lý dữ liệu. Cuộc gọi sẽ không có âm thanh hay hình ảnh cho tới khi quản trị viên triển khai đặt WORKSPACE_RTC_MEDIA_REGION.",
  "rtc.probe.admin": "Chỉ quản trị viên triển khai mới có thể kiểm tra máy chủ chuyển tiếp TURN.",
  "rtc.probe.allocation":
    "Máy chủ từ chối cấp phát{coded, select, yes { (mã {status})} other {}} trước khi yêu cầu thông tin xác thực.",
  "rtc.probe.answers":
    "Máy chủ phản hồi qua {way}{mapped, select, yes { và nhìn thấy máy chủ không gian làm việc tại {address}} other {}}.",
  "rtc.probe.binding": "Máy chủ trả về lỗi cho yêu cầu Binding.",
  "rtc.probe.blocked":
    "Không được dùng địa chỉ liên kết cục bộ, siêu dữ liệu đám mây, địa chỉ không xác định hoặc vòng lặp cho máy chủ chuyển tiếp.",
  "rtc.probe.certificate": "Chứng chỉ TLS không hợp lệ cho tên máy chủ này.",
  "rtc.probe.configure":
    "Chỉ quản trị viên triển khai mới có thể cấu hình máy chủ chuyển tiếp cuộc gọi của bản triển khai.",
  "rtc.probe.distinct": "Dùng các URL STUN hoặc TURN khác nhau.",
  "rtc.probe.dns": "Không phân giải được tên máy chủ.",
  "rtc.probe.failed": "Không gửi được yêu cầu qua {way}.",
  "rtc.probe.format": "Dùng URL STUN hoặc TURN hợp lệ theo RFC 7064/7065 (stun:, stuns:, turn:, turns:).",
  "rtc.probe.host":
    "Địa chỉ chuyển tiếp không được trỏ đến địa chỉ liên kết cục bộ, siêu dữ liệu đám mây hoặc địa chỉ không xác định.",
  "rtc.probe.invalid": "Đây không phải địa chỉ STUN hoặc TURN.",
  "rtc.probe.loopback": "Địa chỉ chuyển tiếp không được trỏ đến máy chủ vòng lặp.",
  "rtc.probe.mismatch":
    "Máy chủ từ chối thông tin xác thực do không gian làm việc tạo: khóa bí mật của máy chủ (coturn: static-auth-secret) không khớp với khóa của không gian làm việc (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.newKey": "Nhập khóa bí mật dùng chung khi thiết lập máy chủ TURN mới.",
  "rtc.probe.open":
    "Máy chủ cấp chuyển tiếp mà không cần thông tin xác thực: bất kỳ ai tìm thấy đều có thể sử dụng. Hãy bật xác thực (coturn: use-auth-secret).",
  "rtc.probe.quota":
    "Yêu cầu chuyển tiếp bị từ chối{coded, select, yes { ({status})} other {}}. Có thể đã hết hạn mức hoặc dung lượng.",
  "rtc.probe.refused": "Kết nối qua {way} bị từ chối.",
  "rtc.probe.relays":
    "Chuyển tiếp qua {way} bằng thông tin xác thực của không gian làm việc{mapped, select, yes {, từ {address}} other {}}.",
  "rtc.probe.required": "Nhập địa chỉ chuyển tiếp và thời hạn hiệu lực hoặc kế thừa cài đặt máy chủ.",
  "rtc.probe.secret":
    "Cần thông tin xác thực nhưng chưa đặt khóa bí mật TURN để tạo thông tin này (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.silent":
    "Không có phản hồi qua {way} trong {seconds, number} giây. Có thể tường lửa chặn hoặc không có dịch vụ lắng nghe.",
  "rtc.probe.timeout": "Không thể kết nối qua {way} trong {seconds, number} giây.",
  "rtc.status.allAddresses":
    "Dịch vụ đa phương tiện đang lắng nghe trên mọi địa chỉ và không công bố địa chỉ nào (WORKSPACE_RTC_ANNOUNCED_ADDRESS): trình duyệt nhận địa chỉ riêng của dịch vụ mà thiết bị bên ngoài mạng có thể không truy cập được. Hãy mở {open}.",
  "rtc.status.and": " và ",
  "rtc.status.clients": "Ứng dụng bên ngoài có thể tham gia: {clients}.",
  "rtc.status.connected":
    "Dịch vụ đa phương tiện đã phản hồi, được ký bằng khóa bí mật: {engine} {version}, hiện có {rooms} phòng, {workers} tiến trình xử lý, mỗi tiến trình {consumers} bên nhận.",
  "rtc.status.connection": "{protocols} {ports}, mỗi kết nối dùng một cổng",
  "rtc.status.grant":
    "Giấy phép tham gia được ký bằng khóa của bản triển khai, dùng chung trên mọi máy chủ của không gian làm việc.",
  "rtc.status.hours": "{count} giờ",
  "rtc.status.invalid": "Địa chỉ STUN hoặc TURN không hợp lệ: {addresses}.",
  "rtc.status.lease":
    "Dịch vụ đa phương tiện sẽ ngắt luồng của thiết bị nếu không gian làm việc không gia hạn trong {seconds} giây: người bị loại khỏi cuộc gọi sẽ mất âm thanh và hình ảnh trong khoảng thời gian đó, ngay cả khi không gian làm việc không kết nối được với dịch vụ.",
  "rtc.status.mediaMissing":
    "Chưa thiết lập dịch vụ đa phương tiện (WORKSPACE_RTC_MEDIA_URL, WORKSPACE_RTC_MEDIA_SECRET). Cuộc gọi vẫn đổ chuông và có thể tham gia nhưng không có âm thanh hay hình ảnh.",
  "rtc.status.minutes": "{count} phút",
  "rtc.status.missingRegion":
    "Chưa khai báo khu vực của dịch vụ đa phương tiện (WORKSPACE_RTC_MEDIA_REGION). Các tổ chức giới hạn nơi xử lý dữ liệu sẽ không có âm thanh hay hình ảnh khi gọi.",
  "rtc.status.network":
    "Dịch vụ đa phương tiện không cho biết nơi trình duyệt truy cập cổng đa phương tiện nên không thể kiểm tra. Phải mở các cổng này cho người tham gia cuộc gọi, ưu tiên UDP và dùng TCP dự phòng.",
  "rtc.status.noClients":
    "Không ứng dụng bên ngoài nào có thể tham gia cuộc gọi, kể cả qua Matrix, SIP hoặc mạng điện thoại.",
  "rtc.status.noGrant":
    "Chưa đặt khóa cấp quyền tham gia dài ít nhất 32 byte (WORKSPACE_RTC_GRANT_KEY). Không thiết bị nào có thể truy cập nội dung đa phương tiện của cuộc gọi.",
  "rtc.status.noLease":
    "Dịch vụ đa phương tiện chưa xác nhận có áp dụng thời hạn cấp quyền đa phương tiện hay không: khi không gian làm việc mất kết nối với dịch vụ, người bị loại khỏi cuộc gọi vẫn giữ được âm thanh và hình ảnh cho tới khi kết nối lại.",
  "rtc.status.noTurn":
    "Chưa thiết lập máy chủ STUN hoặc TURN (WORKSPACE_RTC_TURN_URLS). Thiết bị trên mạng chặn UDP không thể truy cập luồng đa phương tiện.",
  "rtc.status.port": "cổng {port}",
  "rtc.status.ports": "cổng từ {first} đến {last}",
  "rtc.status.private":
    "Dịch vụ đa phương tiện công bố {addresses}, là địa chỉ chỉ mạng nội bộ của nó mới truy cập được: người ở mạng khác sẽ không có âm thanh hay hình ảnh trừ khi có TURN chuyển tiếp. Hãy công bố địa chỉ công khai của dịch vụ (WORKSPACE_RTC_ANNOUNCED_ADDRESS) và mở {open}.",
  "rtc.status.protocol": "Dịch vụ đa phương tiện dùng giao thức {media}, còn không gian làm việc dùng {workspace}.",
  "rtc.status.provider":
    "Cuộc gọi liên kết với {name}, sử dụng giao thức báo hiệu {signaling} và giao thức đa phương tiện {media} của không gian làm việc. {clients}",
  "rtc.status.reachable":
    "Trình duyệt truy cập nội dung đa phương tiện tại {addresses} qua {open}. Hãy mở các cổng này trên tường lửa.",
  "rtc.status.refused":
    "Dịch vụ đa phương tiện đã từ chối khóa bí mật của không gian làm việc. Cần đặt cùng một khóa ở cả hai bên.",
  "rtc.status.region": "Dịch vụ đa phương tiện được khai báo tại {region}, nơi tổ chức của bạn cho phép xử lý dữ liệu.",
  "rtc.status.secretMissing":
    "Khóa bí mật của dịch vụ đa phương tiện (WORKSPACE_RTC_MEDIA_SECRET) bị thiếu hoặc ngắn hơn {length} byte. Mọi cuộc gọi đều không có âm thanh và hình ảnh.",
  "rtc.status.stun":
    "Chỉ có máy chủ STUN. STUN xác định địa chỉ thiết bị nhưng không chuyển tiếp lưu lượng. Thiết bị trên mạng chặn UDP không thể truy cập luồng đa phương tiện. Hãy thêm máy chủ TURN qua TCP hoặc TLS.",
  "rtc.status.timeout":
    "Dịch vụ đa phương tiện không phản hồi kịp thời hoặc không dùng khóa bí mật của không gian làm việc. Cuộc gọi vẫn tiếp tục nhưng không có âm thanh hay hình ảnh cho tới khi kết nối lại.",
  "rtc.status.tls":
    "Thiết bị nhận danh sách máy chủ STUN và TURN cùng thông tin xác thực TURN riêng có hiệu lực trong {lifetime} và được tạo lại khi kết nối lại; TURN có thể truy cập qua TCP hoặc TLS (bao gồm TLS trên cổng 443 cho proxy nghiêm ngặt).",
  "rtc.status.turn":
    "Thiết bị nhận danh sách máy chủ STUN và TURN cùng thông tin xác thực TURN riêng có hiệu lực trong {lifetime}, được cấp lại khi kết nối lại. TURN cũng hỗ trợ TCP hoặc TLS.",
  "rtc.status.turnSecret":
    "Máy chủ TURN đã được thiết lập nhưng thiếu khóa bí mật để tạo thông tin xác thực ngắn hạn (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.status.udp":
    "TURN chỉ dùng UDP. Mạng chỉ cho phép kết nối ra qua TCP hoặc TLS không thể truy cập luồng đa phương tiện. Thêm turn:…?transport=tcp hoặc turns:…. Thông tin xác thực thiết bị có hiệu lực trong {lifetime}.",
  "rtc.status.worker": "{protocols} {ports}, mỗi tiến trình xử lý dùng một cổng",
  "rtc.voice.media": "Không gian làm việc này chưa có dịch vụ đa phương tiện. Tác nhân không thể nói trong cuộc gọi.",
  "rtc.voice.missing":
    "Không gian làm việc này chưa có dịch vụ thoại cho cuộc gọi. Tác nhân không thể nói trong cuộc gọi. Quản trị viên cần đặt địa chỉ và khóa bí mật cho dịch vụ.",
};
