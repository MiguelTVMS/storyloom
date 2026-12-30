import { MEMORY_FORM } from "./memory-forms.js";
import { ASSISTANT_MODEL, HARDWARE_FORM, MOCK_FORM, MODEL_FILTERS, MODEL_SETUP_FORM, SEARCH_DOWNLOAD_FORM, SEARCH_FORM } from "./model-forms.js";
import { PROVIDER_FORM } from "./provider-forms.js";
import { SETTINGS_FOOTER, SETTINGS_FORM } from "./settings-forms.js";

// Forms that ui/index.html mounts with data-form.
export const PAGE_FORMS = {
  memory: MEMORY_FORM,
  "assistant-model": ASSISTANT_MODEL,
  "model-setup": MODEL_SETUP_FORM,
  providers: PROVIDER_FORM,
  "model-filters": MODEL_FILTERS,
  search: SEARCH_FORM,
  "search-download": SEARCH_DOWNLOAD_FORM,
  mocks: MOCK_FORM,
  hardware: HARDWARE_FORM,
  settings: SETTINGS_FORM,
  "settings-footer": SETTINGS_FOOTER,
};
