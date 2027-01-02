export default {
  "automation.breaker.openedBody":
    "{connection}에서 {failures, number}회 연속 실패하여 차단기가 작동했습니다. 복구될 때까지 영향을 받는 워크플로 실행이 보류됩니다. 외부 연락처(직접 연락만 가능): {contact}.",
  "automation.breaker.openedNoContact":
    "{connection}에서 {failures, number}회 연속 실패하여 차단기가 작동했습니다. 복구될 때까지 영향을 받는 워크플로 실행이 보류됩니다.",
  "automation.breaker.openedTitle": "외부 연결 차단기 작동({connection})",
  "automation.connector.poisoningAcknowledged": "위험 확인 후 경고된 MCP 도구 승인됨({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "관리자가 프롬프트 삽입 탐지 결과({rules})를 확인하고 {connector}에서 {tools} 사용을 허용했습니다.",
  "automation.connector.poisoningDetected": "MCP 도구에서 프롬프트 삽입 위험 감지({connector})",
  "automation.connector.poisoningDetectedBody":
    "프롬프트 삽입 패턴({rules})이 감지되어 {connector}의 도구 {tools} 사용을 검토가 끝날 때까지 보류했습니다.",
  "automation.datasync.schemadrift": "스키마 변경으로 워크플로가 일시중지되었습니다",
  "automation.datasync.schemadriftBody":
    "원본 스키마가 변경되어 {flow} 워크플로가 일시중지되었습니다. 재개하기 전에 새 스키마를 검토하고 확인하세요.",
  "automation.notify.announcement": "조직 공지사항이 검토를 기다리고 있습니다",
  "automation.notify.answerKept": "{app}에서 비공개로 답변했습니다",
  "automation.notify.answerKeptBody":
    "대화 참여자 중 이 답변을 볼 수 없는 사람이 있을 수 있어 작업 페이지에 저장했습니다.",
  "automation.notify.review": "개인 워크플로가 검토를 기다리고 있습니다",
  "automation.review.announcement": "{service} 이름으로 {space}({id})의 현재 구성원 {count, number}명에게 게시할까요?",
  "flows.missingEvent": "여기서는 {event} 이벤트가 게시되지 않습니다.",
  "flows.missingStep": "여기서는 {step} 단계가 설치되지 않았거나 워크플로에 제공되지 않습니다.",
  "flows.restart": "로그인 시간이 초과되었거나 로그인 정보를 읽을 수 없습니다. 설정 › 연결에서 다시 로그인하세요.",
  "flows.timeout": "로그인 시간이 초과되었습니다. 다시 로그인하세요.",
  "flows.untitled": "제목 없는 워크플로",
  "automation.refusal.privateOnly":
    "조직에서는 워크플로와 에이전트가 자체 머신의 서비스만 사용하도록 허용하며, {name} 서비스는 여기에 포함되지 않습니다.",
  "automation.refusal.region": "{name}(으)로 아무것도 전송되지 않았습니다. {reason}",
  "automation.refusal.ownServers": "조직에서 개인 MCP 서버를 추가하거나 변경하는 것을 허용하지 않습니다.",
  "automation.refusal.webhooksDepartment": "이 부서에서는 수신 웹훅이 꺼져 있습니다.",
  "automation.refusal.webhooksOrganization": "조직에서 수신 웹훅이 꺼져 있습니다.",
  "automation.refusal.webhooksFix": "관리자에게 조직이나 부서의 수신 웹훅을 켜 달라고 요청하세요.",
  "automation.refusal.privateData":
    "{name}(으)로 아무것도 전송되지 않았습니다. 조직에서는 다음 데이터를 자체 서버에 보관합니다: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {메시지} documents {문서} recordings {녹음 및 녹화} typed {어시스턴트에 입력한 텍스트} files {파일} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "조직에서 개인 연결을 통한 워크스페이스 외부 쓰기를 허용하지 않습니다. “{name}” 연결을 통해 아무것도 전송되지 않았습니다.",
  "automation.refusal.personalWriteApproval":
    "“{name}” 연결을 통해 워크스페이스 외부로 데이터를 보내려면 매번 승인이 필요합니다.",
  "automation.refusal.personalWriteEnded":
    "“{name}” 연결을 통해 아무것도 전송되지 않았습니다. 승인 요청이 거절되었거나 더 이상 유효하지 않습니다.",
  "automation.request.personalWrite.title": "“{name}” 연결을 통해 데이터를 보낼까요?",
  "automation.request.personalWrite.message":
    "개인 연결 “{name}”에서 워크스페이스 외부의 {address}(으)로 데이터를 보냅니다.",
};
