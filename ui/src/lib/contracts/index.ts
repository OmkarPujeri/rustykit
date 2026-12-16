import { registerContracts } from "../toolContract";
import { CALC_CONTRACTS } from "./calc";
import { DEV_DATA_TEXT_CONTRACTS } from "./dev-data-text";
import { MEDIA_MISC_CONTRACTS } from "./media-misc";
import { PDF_IMAGE_CONTRACTS } from "./pdf-image";

// Every catalog mode must land in exactly one table; duplicate keys across
// tables would silently overwrite, so keep engine ownership disjoint.
registerContracts(PDF_IMAGE_CONTRACTS, "bespoke");
registerContracts(DEV_DATA_TEXT_CONTRACTS, "bespoke");
registerContracts(CALC_CONTRACTS, "bespoke");
registerContracts(MEDIA_MISC_CONTRACTS, "bespoke");

export const CONTRACT_TABLES = {
  "pdf-image": PDF_IMAGE_CONTRACTS,
  "dev-data-text": DEV_DATA_TEXT_CONTRACTS,
  calc: CALC_CONTRACTS,
  "media-misc": MEDIA_MISC_CONTRACTS,
};
