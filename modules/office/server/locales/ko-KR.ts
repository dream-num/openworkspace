export default {
  "office.author.agent": "{name}(AI)",
  "office.starter.pending": "편집자가 템플릿으로 파일 만들기를 완료해야 합니다. 잠시 후 다시 시도하세요.",
  "office.author.app": "{name}(앱)",
  "office.author.delegated": "{person}({app}을 통해, AI)",
  "office.covers.browser": "표지 서비스에는 Chromium 브라우저가 필요합니다(`pnpm covers`).",
  "office.covers.missing": "표지 서비스를 사용할 수 없습니다.",
  "office.covers.page": "표지 서비스에는 빌드된 렌더링 페이지가 필요합니다(`pnpm build:render`).",
  "office.covers.setup": "파일 표지를 사용하려면 WORKSPACE_COVERS_URL을 설정하거나 `pnpm covers`를 실행하세요.",
  "office.generate.audioName": "{name} (오디오)",
  "office.review.disabled":
    "조직에서 작업 트리를 제공하지 않습니다. 관리자가 관리 콘솔의 기능 메뉴에서 사용 설정할 수 있습니다.",
  "office.review.service":
    "이 서버에서 문서의 작업 트리를 관리하는 공동작업 서비스가 실행되지 않아 에이전트의 변경사항을 검토용으로 따로 저장할 수 없습니다.",
  "office.review.staleDiscardedBody":
    "병합되지 않은 에이전트 작업 트리가 {days, number}일 동안 확인되지 않아 폐기되었습니다.",
  "office.review.staleDiscardedTitle": "기한이 지난 에이전트 초안 폐기됨",
  "office.review.staleReminderBody":
    "에이전트 작업 트리가 {days, number}일 넘게 대기 중입니다. 최신 문서와 다시 대조했습니다.",
  "office.review.staleReminderTitle": "병합되지 않은 에이전트 초안 검토 대기 중",
  "office.refusal.file": "이 파일이 없거나 공유되지 않았습니다.",
  "office.refusal.worktree": "이 작업 트리가 더 이상 없거나 볼 수 없습니다.",
  "office.refusal.worktreeHidden":
    "에이전트의 작업 트리는 이 문서를 편집할 수 있는 사람과 검토자만 열 수 있습니다. 아직 병합되지 않은 변경 내용이 들어 있습니다.",
  "office.review.staleWaiting": "{agent}의 초안이 {days, plural, other {#일}} 동안 확인을 기다리고 있습니다.",
  "office.review.staleConflict": "{agent}의 초안이 더 이상 문서와 맞지 않습니다. 다른 사람이 같은 부분을 변경했습니다.",
  "office.review.staleDiscardRule": "아무도 확인하지 않으면 {days, plural, other {#일}} 후에 폐기됩니다.",
  "office.review.staleDiscarded":
    "{agent}의 초안은 {days, plural, other {#일}} 동안 확인되지 않아 폐기되었습니다. 문서는 변경되지 않았습니다.",
  "office.review.openDraft": "초안 검토",
};
