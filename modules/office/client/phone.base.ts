import { UniverBaseDashboardMobileUIPlugin } from "@univerjs-pro/bases-dashboard-ui";
import { UniverBasesMobileUIPlugin } from "@univerjs-pro/bases-ui";
import { sharedPhonePlugins, workbench } from "./phone.shared.ts";
import { phonePlugins } from "./phone.ts";

// Smart tables on a phone.
export default phonePlugins(
  [...sharedPhonePlugins, UniverBasesMobileUIPlugin, UniverBaseDashboardMobileUIPlugin],
  workbench,
);
