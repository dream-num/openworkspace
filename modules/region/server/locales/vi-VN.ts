export default {
  "region.finding.blocked": "Không thể bắt đầu kế hoạch: {findings}",
  "region.finding.elsewhere":
    "Dữ liệu của tổ chức nằm ở khu vực {source}, còn bản triển khai này ở khu vực {home}. Hãy yêu cầu di chuyển tại bản triển khai đang lưu dữ liệu.",
  "region.finding.idle": "Tổ chức không có nhiệm vụ nào đang chạy.",
  "region.finding.missing": "Khu vực {target} chưa đăng ký lưu trữ {storage} mà mọi tổ chức đều cần.",
  "region.finding.none": "Chưa có nhà cung cấp nào khai báo nơi lưu hoặc xử lý dữ liệu.",
  "region.finding.outside": "Sau khi di chuyển, chính sách lưu trú dữ liệu sẽ không cho phép {providers}.",
  "region.finding.policy": "Chính sách lưu trú dữ liệu của tổ chức cho phép lưu dữ liệu tại khu vực {target}.",
  "region.finding.providers":
    "Mọi nhà cung cấp tổ chức đang dùng đều tuân thủ chính sách lưu trú dữ liệu sau khi di chuyển.",
  "region.finding.same": "Tổ chức đã thuộc khu vực {target}.",
  "region.finding.source": "Dữ liệu của tổ chức ở đây, trong khu vực {source}.",
  "region.finding.target": "Khu vực {target} lưu trữ {storage}.",
  "region.finding.tasks":
    "Có {count, plural, other {#}} nhiệm vụ của tổ chức đang chạy. Khi chuyển đổi, các nhiệm vụ này sẽ tạm dừng rồi tiếp tục sau.",
  "region.finding.transport":
    "Bản triển khai một khu vực này không hỗ trợ chuyển dữ liệu sang khu vực khác. Mỗi khu vực hoạt động như một cụm độc lập với kho lưu trữ riêng.",
  "region.finding.unregistered":
    "Chưa có khu vực {target} nào được đăng ký. Quản trị viên triển khai cần đăng ký khu vực này trước.",
  "region.operations.complete": "Mỗi ngôn ngữ giao diện đều có bản dịch riêng.",
  "region.operations.fallback":
    "Môi trường chạy không tự định dạng được {tags}. Số và ngày sử dụng định dạng dự phòng. Hãy chạy Node.js với ICU đầy đủ.",
  "region.operations.fonts":
    "Máy chủ này chưa đăng ký bộ phông chữ nào và không quản lý phông chữ hay phiên bản cho tiếng Trung, Nhật, Hàn hoặc Ả Rập.",
  "region.operations.icu": "Môi trường chạy tự định dạng cả {count, number} ngôn ngữ giao diện (ICU {version}).",
  "region.operations.languages":
    "Bản dịch của {missing, number} trong số {count, number} ngôn ngữ giao diện đang chờ duyệt.",
  "region.operations.moves": "Có thể chuyển tổ chức sang khu vực khác.",
  "region.operations.noMoves":
    "Bản triển khai này chỉ có một khu vực. Có thể lập kế hoạch chuyển nhưng không thể bắt đầu.",
  "region.operations.none": "Không có mô-đun nào khai báo nhà cung cấp bên ngoài kho lưu trữ của không gian làm việc.",
  "region.operations.providerFailure":
    "{modules} không xác định được nơi các nhà cung cấp lưu trữ và xử lý dữ liệu. {reason}",
  "region.operations.providers": "{count, plural, other {# nhà cung cấp}} đã khai báo nơi lưu trữ và xử lý dữ liệu.",
  "region.operations.residency": "Tính năng kiểm tra nơi lưu trú dữ liệu đang phản hồi. Chính sách được đọc từ {keys}.",
  "region.operations.residencyFailure":
    "Không thể kiểm tra nơi lưu trú dữ liệu nên mọi tác vụ lưu, xử lý hoặc gửi dữ liệu của tổ chức đều tạm dừng. {reason}",
  "region.operations.timeZones": "Múi giờ sử dụng cơ sở dữ liệu IANA phiên bản {version}, gồm {count, number} múi giờ.",
  "region.operations.unknown": "không rõ",
  "region.operations.unknownZone":
    "Không xác định được phiên bản cơ sở dữ liệu múi giờ nên không dùng cơ sở dữ liệu này để lập lịch.",
  "region.operations.zoneFailure":
    "Không thể tin cậy dữ liệu múi giờ tại đây ({reason}). Lịch và hạn chót phụ thuộc vào múi giờ bị tạm dừng.",
  "region.policy.home":
    "Dữ liệu của tổ chức nằm ở khu vực {region} còn bản triển khai này ở {home}. Không được {action, select, store {lưu} other {xử lý}} dữ liệu tại đây.",
  "region.policy.moving":
    "Tổ chức đang được chuyển sang khu vực {region}. Việc lưu trữ, xử lý và gửi dữ liệu tạm dừng cho đến khi quá trình chuyển đổi hoàn tất.",
  "region.policy.restricted":
    "Không được {action, select, store {lưu} other {xử lý}} dữ liệu của tổ chức tại khu vực {region}. Chính sách chỉ cho phép {own}{otherRegions, select, yes { và {permitted}} other {}}.",
  "region.policy.send":
    "Không được gửi dữ liệu của tổ chức đến {kind, select, region {khu vực {target}} other {{target}}}. Chính sách lưu trú dữ liệu cho phép: {outside, select, yes {{permitted}} other {không cho phép gửi ra bên ngoài}}.",
  "region.policy.unavailable":
    "Không thể kiểm tra vị trí được phép {action, select, store {lưu} process {xử lý} other {gửi}} dữ liệu. Đã dừng thao tác. {reason}",
  "region.policy.unknown":
    "Tổ chức thuộc khu vực {region} mà bản triển khai này không nhận diện được. Mọi thao tác với dữ liệu đều dừng lại cho đến khi người vận hành đăng ký khu vực này.",
  "region.policy.unspecified":
    "Chưa có thông tin nơi gửi dữ liệu của tổ chức, trong khi chính sách lưu trú dữ liệu giới hạn đích gửi đến.",
  "region.refusal.region": "Không có khu vực {region}.",
  "region.refusal.move": "Không có lượt di chuyển này trong tổ chức.",
};
