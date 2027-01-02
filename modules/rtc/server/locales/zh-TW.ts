export default {
  "rtc.invite.meeting": "只能在進行中的會議裡撥打電話給成員。",
  "rtc.invite.present": "這位成員已在會議中或正在等候加入。",
  "rtc.hearing.media": "工作區未設定媒體服務。無法聽到通話內容。",
  "rtc.hearing.transcription": "即時字幕和聆聽會議室語音需要轉錄模組，此工作區未執行該模組。",
  "rtc.hearing.voice": "工作區未設定通話語音服務。無法聽到通話內容。請由管理員設定服務位址和密鑰。",
  "rtc.media.forbidden": "你的組織不允許在 {region} 處理資料。通話將繼續，但沒有音訊或視訊。",
  "rtc.media.incomplete": "媒體服務尚未設定完成。管理員可前往「管理控制台 › 應用程式 › 通話」查看缺少的設定。",
  "rtc.media.missing": "未設定媒體服務。仍會響鈴且可加入通話，但沒有音訊或視訊。",
  "rtc.media.restricted": "依目前的資料區域政策，無法處理媒體。通話將繼續，但沒有音訊或視訊。",
  "rtc.media.unavailable": "目前沒有可供新通話使用的媒體伺服器。",
  "rtc.media.undeclared":
    "媒體服務未宣告區域，且你的組織限制處理資料的地區。部署管理員設定 WORKSPACE_RTC_MEDIA_REGION 前，通話沒有音訊或視訊。",
  "rtc.probe.admin": "只有部署管理員可以測試 TURN 中繼。",
  "rtc.probe.allocation": "伺服器在要求憑證前拒絕分配要求{coded, select, yes {（{status}）} other {}}。",
  "rtc.probe.answers": "透過 {way} 回應{mapped, select, yes {，偵測到的工作區伺服器位址為 {address}} other {}}。",
  "rtc.probe.binding": "伺服器回應 Binding 要求時傳回錯誤。",
  "rtc.probe.blocked": "中繼不得使用連結本機、雲端中繼資料、未指定或回送位址。",
  "rtc.probe.certificate": "TLS 憑證不適用於此主機名稱。",
  "rtc.probe.configure": "只有部署管理員可以設定通話中繼。",
  "rtc.probe.distinct": "請使用不重複的 STUN 或 TURN 網址。",
  "rtc.probe.dns": "無法解析主機名稱。",
  "rtc.probe.failed": "無法透過 {way} 發出要求。",
  "rtc.probe.format": "請使用符合 RFC 7064/7065 的 STUN 或 TURN 網址（stun:, stuns:, turn:, turns:）。",
  "rtc.probe.host": "中繼位址不得指向連結本機、雲端中繼資料或未指定位址。",
  "rtc.probe.invalid": "這不是 STUN 或 TURN 位址。",
  "rtc.probe.loopback": "中繼位址不得指向回送主機。",
  "rtc.probe.mismatch":
    "憑證遭拒。伺服器密鑰（coturn: static-auth-secret）與工作區密鑰（WORKSPACE_RTC_TURN_SECRET）不符。",
  "rtc.probe.newKey": "設定新的 TURN 主機時請提供共用密鑰。",
  "rtc.probe.open": "任何人無須憑證即可使用此中繼。請啟用驗證（coturn: use-auth-secret）。",
  "rtc.probe.quota": "中繼要求遭拒{coded, select, yes {（{status}）} other {}}。可能已達配額或容量上限。",
  "rtc.probe.refused": "伺服器拒絕透過 {way} 連線。",
  "rtc.probe.relays": "使用工作區憑證透過 {way} 中繼{mapped, select, yes {，位址為 {address}} other {}}。",
  "rtc.probe.required": "請填寫中繼位址和有效期，或選擇繼承主機設定。",
  "rtc.probe.secret": "伺服器要求提供憑證，但尚未設定產生憑證所需的 TURN 密鑰（WORKSPACE_RTC_TURN_SECRET）。",
  "rtc.probe.silent":
    "透過 {way} 發出要求後 {seconds, number} 秒內未收到回應。防火牆可能已封鎖連線，或沒有服務在監聽。",
  "rtc.probe.timeout": "無法在 {seconds, number} 秒內透過 {way} 連線。",
  "rtc.status.allAddresses":
    "媒體服務監聽所有位址，卻未公告任何位址（WORKSPACE_RTC_ANNOUNCED_ADDRESS）。瀏覽器收到的是服務本身的位址，外部網路可能無法連線。請開放 {open}。",
  "rtc.status.and": " 和 ",
  "rtc.status.clients": "可加入的外部用戶端為 {clients}。",
  "rtc.status.connected":
    "媒體服務已使用密鑰簽署回應。{engine} {version} 目前有 {rooms} 間會議室和 {workers} 個工作程序，每個程序可處理 {consumers} 個消費者。",
  "rtc.status.connection": "{protocols} {ports}，每個連線一個連接埠",
  "rtc.status.grant": "加入憑證以部署金鑰簽署，工作區的每台伺服器均使用同一把金鑰。",
  "rtc.status.hours": "{count} 小時",
  "rtc.status.invalid": "以下不是 STUN 或 TURN 位址：{addresses}。",
  "rtc.status.lease":
    "若工作區在 {seconds} 秒內未續約，媒體服務就會停止該裝置的媒體傳輸。即使工作區無法連到服務，被移除的人也會在此期限內失去音訊和視訊。",
  "rtc.status.mediaMissing":
    "尚未設定媒體服務（WORKSPACE_RTC_MEDIA_URL 與 WORKSPACE_RTC_MEDIA_SECRET）。通話仍會響鈴且可加入，但不會有音訊或視訊。",
  "rtc.status.minutes": "{count} 分鐘",
  "rtc.status.missingRegion":
    "媒體服務尚未宣告所在區域（WORKSPACE_RTC_MEDIA_REGION）。若機構政策限制資料處理地區，通話將無法使用音訊或視訊。",
  "rtc.status.network":
    "媒體服務未說明瀏覽器連線至媒體連接埠的位址，因此無法檢查。連接埠必須對通話中的參與者開放，優先使用 UDP，並以 TCP 作為備援。",
  "rtc.status.noClients": "任何外部用戶端都無法加入通話，包括 Matrix 用戶端、SIP 和電話網路。",
  "rtc.status.noGrant": "尚未設定至少 32 位元組的加入憑證金鑰（WORKSPACE_RTC_GRANT_KEY），因此沒有裝置能存取通話媒體。",
  "rtc.status.noLease":
    "媒體服務未確認會強制執行媒體授權期限。若工作區無法連到服務，被移除的參與者仍可使用音訊和視訊，直到恢復連線。",
  "rtc.status.noTurn":
    "尚未設定 STUN 或 TURN 伺服器（WORKSPACE_RTC_TURN_URLS）。若裝置位於封鎖 UDP 的網路中，將無法連線至媒體服務。",
  "rtc.status.port": "連接埠 {port}",
  "rtc.status.ports": "連接埠 {first} 至 {last}",
  "rtc.status.private":
    "媒體服務公告的 {addresses} 僅限其內部網路存取；除非透過 TURN 轉送，否則外部使用者將沒有音訊和視訊。請公告其公開位址（WORKSPACE_RTC_ANNOUNCED_ADDRESS）並開放 {open}。",
  "rtc.status.protocol": "媒體服務使用通訊協定 {media}，工作區使用 {workspace}。",
  "rtc.status.provider": "通話由 {name} 提供，使用工作區的信令通訊協定 {signaling} 和媒體通訊協定 {media}。{clients}",
  "rtc.status.reachable": "瀏覽器透過 {open} 存取 {addresses} 的媒體。請在防火牆中開放這些連接埠。",
  "rtc.status.refused": "媒體服務拒絕了工作區的密鑰。兩端必須設定相同的密鑰。",
  "rtc.status.region": "媒體服務宣告的區域為 {region}，你的機構允許在該區域處理資料。",
  "rtc.status.secretMissing":
    "媒體服務密鑰（WORKSPACE_RTC_MEDIA_SECRET）未設定或少於 {length} 位元組，所有通話都將沒有音訊或視訊。",
  "rtc.status.stun":
    "僅設定了 STUN 伺服器。STUN 只能找出裝置位址，無法轉送流量，因此位於封鎖 UDP 網路中的裝置無法連線至媒體服務。請新增支援 TCP 或 TLS 的 TURN 伺服器。",
  "rtc.status.timeout":
    "媒體服務未及時回應，或未使用工作區的密鑰。在服務正常回應前，參與者仍可留在通話中，但不會有音訊或視訊。",
  "rtc.status.tls":
    "裝置會取得 STUN 和 TURN 伺服器清單，以及有效期限為 {lifetime} 的專屬 TURN 憑證，並在重新連線時重新產生。TURN 也支援透過 TCP 或 TLS 連線（包含供嚴格 Proxy 使用的連接埠 443 TLS）。",
  "rtc.status.turn":
    "裝置會取得 STUN 和 TURN 伺服器清單，以及有效期限為 {lifetime} 的專屬 TURN 憑證，並在重新連線時重新產生。TURN 也支援透過 TCP 或 TLS 連線。",
  "rtc.status.turnSecret": "已設定 TURN 伺服器，但缺少用來產生短期憑證的密鑰（WORKSPACE_RTC_TURN_SECRET）。",
  "rtc.status.udp":
    "TURN 僅設定了 UDP，若網路只允許 TCP 或 TLS 對外連線，將無法存取媒體。請新增 turn:…?transport=tcp 或 turns:…。裝置取得的憑證有效期限為 {lifetime}。",
  "rtc.status.worker": "{protocols} {ports}，每個背景工作程序一個連接埠",
  "rtc.voice.media": "此工作區未設定媒體服務，因此代理程式無法在通話中發言。",
  "rtc.voice.missing": "此工作區未設定通話語音服務，因此代理程式無法在通話中發言。請由管理員設定其位址和密鑰。",
};
