# Forms

The app uses two form layouts. New screens should use one of them and build controls with `ui/form-controls.js`.

## Setting row

A setting row is the layout for Settings, model setup, Providers, and Local network. It has an icon, a name, an optional note, and the control on the right.

Build one with `kit.row(icon, title, note, controls)`. Put several controls in `kit.control(...)` when they belong together. Pass `"label"` as the sixth argument when pressing the name should reach the control.

Use a setting row when the value is one choice, a switch, a short field, or a button, and the name should stay visible beside it.

## Field

A field stacks the label above the control. Profiles, the new-chat form, response lengths, and helper debugging use it.

Build one with `kit.field(label, control)`.

Use a field when the control needs the full width, such as a name, a long text, or a set of lengths.

## Shared builders

`controlKit(document)` returns builders for controls that JavaScript creates and redraws:

- `element` creates a node and assigns properties.
- `button` and `help` make icon buttons. `help` also marks the button as a help link.
- `textButton` and `chip` make text buttons. A chip records whether it is pressed.
- `row`, `field`, and `fieldset` make the layouts.
- `select`, `input`, `textarea`, and `check` make labeled controls and call back on change.
- `input` accepts `min`, `max`, and `step`. `input` and `select` can submit on Enter.
- `note` makes a status line.
- `composer` makes the message bar shared by chats and the assistant: the activity line, a text box that grows up to 180 pixels, speech, stop, send, and the hint. Enter sends, Shift+Enter adds a line, and Enter during text composition does neither. `round` makes the extra round buttons in that bar.
- `filePicker` makes an icon button that opens a hidden file input, with an optional line that names the chosen file.

Providers, the model picker, search filters, image model parts, runners, Local network, response settings, and helper debugging use this kit. `ui/provider-controls.js` re-exports `controlKit` for older imports.

## Page forms

The fixed forms of Memory, Settings, Models, and Providers are described with `form` from the same file:

- `ui/memory-forms.js` describes the memory bank form. Its `memoryItem` builds each saved fact or summary.

- `ui/settings-forms.js` describes Settings.
- `ui/model-forms.js` describes model setup, model file filters, model search, mock models, and Hardware.
- `ui/provider-forms.js` describes Providers, including the Local runtime and defaults.

`form` builders take catalog keys and keep them bound with `data-i18n`, so the app language still applies:

- `group` and `card` make a titled section with an optional help link.
- `rows` stacks setting rows.
- `setting` makes a row. It labels its control and puts the help link before a checkbox or after other controls.
- `slider` makes a row with a slider and a number field. The slider's accessible name adds the word slider. Leave out the slider limits for a number alone.
- `field` makes a stacked label and control.
- `input`, `number`, `check`, `select`, `option`, and `textarea` make controls.
- `action`, `textButton`, `chip`, and `help` make buttons.
- `note`, `status`, `alert`, and `hint` make messages.

`ui/page-forms.js` lists these forms. `ui/index.html` marks each container with `data-form`, and `mountForms` fills them before the rest of `ui/app.js` runs. Element ids stay the same, so the code that reads and saves each control is unchanged. `mountForms` leaves containers for other forms alone. Tests read the filled page through `renderedPage` in `ui/tests/form-page.js`.

`ui/chat-forms.js` builds the new-chat form, chat settings, chat and history search, the composer, and the message editor. `ui/profile-forms.js` builds the profile fields, the photo and gallery image pickers, the gallery generation form, and the profile conversation options. Both fill the `data-form` containers in `ui/index.html` when `app.js` loads and mark their text with `data-i18n` attributes. The assistant window uses the kit, the same composer, and the same message editor.

## Saving

Settings and the model pages use the same Save button from `saveButton` in `ui/settings-draft.js`. Choosing a provider or a model applies at once. Every setting waits for Save.

- `createSettingsDraft` writes each Settings change into the advanced settings text and keeps unsaved changes when the app refreshes.
- On a model page, Save setup stores the setup, image and audio settings, image parts, Thinking, the image-reading switch, and the Embedding and Content guard settings.

## Model behavior numbers

`ui/behavior-fields.js` describes each model behavior number once: its label, icon, limits, step, and slider range. `behaviorRow` builds the row, `behaviorValue` reads a value within those limits, and `syncBehavior` keeps the slider and number together. Model setup, Settings model defaults, image, audio, Embedding, and Content guard all use it. Content guard reply length and context length override the limits with the ranges the core enforces. `defaultField` lets Settings use 0 for an automatic context length or max tokens.

## Provider and model pickers

- `ui/provider-picker.js` builds and fills the provider dropdown on model pages, Providers, and model search.
- `ui/model-picker.js` builds every model menu with `fillModelMenu` and the searchable model list with `modelList`. The model page menu, the Image recognition menu in Conversation, and the speech-to-text menu use it. `createModelChoice` holds the model of the open page.

`ui/tests/shared-forms.test.js` fails when a Settings or Models module builds a field by hand.

## What is still separate

The media viewer and the page headers are not forms.

## How to choose

Use a setting row for a named option on Settings, Models, or Providers. Use a field for a form the user fills in, such as a profile or a new chat. Describe a fixed page form with `form`, and use `controlKit` for controls that change while the page is open.
