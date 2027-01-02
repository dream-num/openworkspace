export default {
  "models.learning.proposal.accept": "수락",
  "models.learning.proposal.enable": "수락하고 활성화",
  "models.learning.proposal.decline": "거절",
  "models.learning.proposal.weekly":
    "매주 {weekday} 09:00({zone})에 실행하는 것을 제안합니다. 활성화하기 전에 작업 제안에서 시간을 변경할 수 있습니다. ‘수락하고 활성화’를 선택하면 지정한 시간이 적용되며, ‘수락’을 선택하면 나중에 워크플로에서 사용할 수 있도록 비활성 초안으로 저장됩니다. ‘거절’을 선택하면 워크플로가 생성되지 않습니다.",
  "models.learning.proposal.weeklyTime": "매주 {weekday} {time}({zone})",
  "models.learning.proposal.saveDraft": "초안 저장",
  "models.learning.proposal.enableWeekly": "매주 실행",
  "models.learning.proposal.varying": "작업 시간이 일정하지 않습니다. 초안을 저장하거나 활성화 전에 시간을 선택하세요.",
  "models.learning.proposal.manual":
    "미리보기에서는 변경 사항이 적용되지 않습니다. 수동으로 실행할 때마다 요청 1건을 제출하고 검토자와 참조인에게 알릴 수 있으며, 최종 결정은 사람이 내립니다.\n{paths}",
  "models.learning.proposal.preview": "실행 미리보기",
  "models.learning.proposal.saved": "저장한 워크플로 열기",
  "models.learning.proposal.inactive": "비활성 상태로 저장했습니다. 워크플로에서 단계와 일정을 확인하세요.",
  "models.learning.proposal.active": "워크플로가 활성화되었습니다. 워크플로에서 시작 조건과 단계를 확인하세요.",
  "models.learning.proposal.route": "요청 {count}건에서 학습한 승인 경로 검토",
  "models.learning.proposal.pair": "수동 스킬이나 일정 또는 둘 다 선택하세요. 각 선택에는 승인이 필요합니다.",
  "models.connect.key": "제공업체가 키를 거부했습니다(401). 저장된 내용이 없습니다. API 키를 확인하고 다시 시도하세요.",
  "models.connect.denied":
    "제공업체가 액세스를 거부했습니다(403). 저장된 내용이 없습니다. 키에 모델 사용 권한이 있는지 확인하세요.",
  "models.connect.limit":
    "제공업체가 요청 빈도를 제한하고 있습니다(429). 저장된 내용이 없습니다. 나중에 다시 시도하세요.",
  "models.connect.status":
    "제공업체가 HTTP {status} 응답을 반환했습니다. 저장된 내용이 없습니다. API 주소와 모델 액세스 권한을 확인하세요.",
  "models.connect.failed":
    "모델 연결을 확인할 수 없습니다. 저장된 내용이 없습니다. API 주소와 네트워크를 확인하고 다시 시도하세요.",
  "models.connect.noChat":
    "{provider}에서 제공하는 채팅 모델이 없습니다. 저장된 내용이 없습니다. 다른 제공업체를 선택하거나 연결을 직접 추가하세요.",
  "models.connect.noAnswer":
    "{model}의 응답이 비어 있습니다. 저장된 내용이 없습니다. 다른 제공업체를 사용하거나 연결을 직접 추가하세요.",
  "models.feature.allOff": "{name}의 모든 사용이 중지되었습니다.",
  "models.feature.changed": "추천 항목이 변경되었습니다. 사용 가능한 AI 기능을 다시 검토하세요.",
  "models.feature.noModel":
    "{name} 기능에 사용할 수 있는 모델이 선택되지 않았습니다. 관리자가 관리 콘솔 › 앱 › AI 모델 및 정책 › 기능에서 선택할 수 있습니다.",
  "models.feature.off":
    "조직에서 {name} 기능을 사용 중지했습니다. 관리자가 관리 콘솔 › 앱 › AI 모델 및 정책 › 기능에서 켤 수 있습니다.",
  "models.feature.queues": "이 서버는 큐를 실행하지 않으며(WORKSPACE_WORKER 꺼짐), 모델은 큐를 통해 호출됩니다.",
  "models.feature.withheld":
    "이 배포 환경에서는 {name} 기능을 제공하지 않습니다. 관리자가 {setting}에서 {id} 항목을 제거하면 제공할 수 있습니다.",
  "models.learning.erasure.notify.body":
    "참여자가 학습 데이터 삭제를 요청했습니다. 내보낸 버전 {count, number}개({releases})에 이 데이터가 포함되어 있습니다. 이후 버전에서는 이 참여자의 데이터를 제외하며, 이미 학습한 외부 모델은 다시 학습해야 합니다.",
  "models.learning.erasure.notify.title": "학습 데이터 삭제가 내보낸 데이터 세트 버전에 영향을 줍니다",
  "models.learning.proposal.flow.body":
    "{count, number}주 연속 {weekday}에 {label} 작업을 실행했습니다. 내 학습 데이터에서 검토하고 수락하면 예약된 워크플로 초안이 생성됩니다.",
  "models.learning.proposal.flow.friday": "금요일",
  "models.learning.proposal.flow.monday": "월요일",
  "models.learning.proposal.flow.saturday": "토요일",
  "models.learning.proposal.flow.sunday": "일요일",
  "models.learning.proposal.flow.thursday": "목요일",
  "models.learning.proposal.flow.title": "매주 {weekday}에 정리하는 {label} 작업을 워크플로로 만들까요?",
  "models.learning.proposal.flow.tuesday": "화요일",
  "models.learning.proposal.flow.wednesday": "수요일",
  "models.member.denied": "개인 모델에 액세스할 수 없습니다. 조직 정책을 확인하거나 설정을 다시 여세요.",
  "models.member.failed": "개인 모델을 확인하거나 연결할 수 없습니다. 키와 모델을 확인하세요.",
  "models.provider.degraded.body":
    "현재 {use}에 사용할 모델 제공업체에 연결할 수 없습니다. 일반 규칙은 AI 모델 없이 계속 실행됩니다.",
  "models.provider.degraded.title": "AI 모델을 사용할 수 없어 규칙 전용 모드로 전환했습니다",
  "models.provider.limited.body":
    "제공업체에서 {use}에 사용하는 모델의 요청을 제한하고 있습니다(429). 잠시 후 다시 시도하세요. 일반 규칙은 AI 모델 없이 계속 실행됩니다.",
  "models.provider.limited.title": "AI 모델 요청이 일시적으로 제한됨",
  "models.release.guardrail.breach.body":
    "프로세스 또는 주의 관리 기준을 벗어나 부서 배포를 일괄 롤백했습니다. 자세한 내용은 AI 릴리스 기록을 확인하세요.",
  "models.release.guardrail.breach.title": "P0: AI 릴리스 {release} 자동 롤백",
  "models.refusal.choice": "{model} 모델은 더 이상 선택할 수 없습니다. 다른 모델을 선택하세요.",
  "models.refusal.evaluateFirst": "이 모델을 승격하기 전에 평가하세요.",
  "models.refusal.tidy": "조직에서 음성 입력의 텍스트 다듬기를 켜지 않았습니다.",
  "models.learning.proposal.open": "내 학습 데이터 열기",
  "models.learning.erasure.open": "학습 데이터 열기",
  "models.release.open": "AI 릴리스 열기",
  "models.provider.open": "AI 연결 열기",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {1차 통과율} overdueShare {기한 초과 비율} discardRate {폐기율} cardConfirmRate {카드 확인율} escalationRate {P0 에스컬레이션 비율} detailOpenRate {세부정보 열람률} badFeedbackRate {‘나쁨’ 평가 비율} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (한도 {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {주기 시간(분)} costPerCase {사례당 비용(USD)} satisfaction {만족도 점수} throughput {1인당 주간 사례 수} p0Alerts {1인당 일일 P0 알림 수} timeToDecision {결정 소요 시간(분)} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (한도 {limit, number})",
  "models.refusal.replayBudget":
    "이 재실행에는 약 {cost}의 비용이 들며, 이번 달 재실행 예산은 {left} 남아 있습니다. 관리자가 예산을 늘릴 수 있습니다.",
};
