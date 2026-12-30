import { fill } from "./i18n.js";
import { controlKit } from "./form-controls.js";

const clone = (value) => JSON.parse(JSON.stringify(value));

export function formatName(format, copy) {
  if (format.id === "sms") return copy.responseSms;
  if (format.id === "long-text") return copy.responseLongText;
  return format.name;
}

export function lengthName(length, copy) {
  switch (length) {
    case "short":
      return copy.responseShort;
    case "normal":
      return copy.responseNormal;
    case "long":
      return copy.responseLong;
    case "longest":
      return copy.responseLongest;
    default:
      return length;
  }
}

export function responseLinkKey(formatId, part) {
  return `${formatId}_${part}`.replace(/-/g, "_");
}

export function createResponseSettings({ document, container, backend, copy }) {
  let saved = null;
  let draft = null;
  let loading = null;

  const { element, field, fieldset, input, option, row, select, textarea } = controlKit(document);

  function dirty() {
    return saved !== null && JSON.stringify(saved) !== JSON.stringify(draft);
  }

  function render() {
    if (!draft) return;
    const c = copy();
    const formatSelect = select(
      "response-format",
      c.responseType,
      draft.formats.map((format) => [format.id, formatName(format, c)]),
      draft.selected_format,
      (value) => {
        draft.selected_format = value;
        fillLengths();
      },
    );

    const lengthSelect = select("response-length", c.responseLength, [], draft.selected_length, (value) => {
      draft.selected_length = value;
    });
    const fillLengths = () => {
      const format = draft.formats.find((item) => item.id === draft.selected_format);
      lengthSelect.replaceChildren(
        ...format.lengths.map((item) => {
          const name = lengthName(item.length, c);
          const count = String(item.characters).trim();
          return option(item.length, count ? fill(c.responseLengthCount, { length: name, count }) : name);
        }),
      );
      lengthSelect.value = draft.selected_length;
    };
    fillLengths();

    const sections = [
      element("div", { className: "rows" }, [
        row("text", c.responseType, "", [formatSelect], "setting", "label"),
        row("format", c.responseLength, "", [lengthSelect], "setting", "label"),
      ]),
    ];

    draft.formats.forEach((format, index) => {
      const name = formatName(format, c);
      const style = textarea(`response-style-${index}`, `${name}: ${c.responseStyle}`, format.style, (value) => {
        format.style = value;
      });
      style.setAttribute("data-link-key", responseLinkKey(format.id, "style"));

      const lengths = format.lengths.map((item) => {
        const target = input(
          `response-${index}-${item.length}`,
          `${name}: ${lengthName(item.length, c)} (${c.responseCharacters})`,
          String(item.characters),
          (value) => {
            const text = value.trim();
            item.characters = /^\d+$/.test(text) ? Number(text) : value;
            fillLengths();
          },
          { type: "number", min: 1, max: 10000, step: 1 },
        );
        target.setAttribute("data-link-key", responseLinkKey(format.id, item.length));
        return field(lengthName(item.length, c), target);
      });

      sections.push(
        fieldset(name, [
          field(c.responseStyle, style),
          element("p", { className: "note", textContent: c.responseTargets }),
          element("div", { className: "response-lengths" }, lengths),
        ]),
      );
    });
    container.replaceChildren(...sections);
  }

  // Store numeric input as numbers when it is unchanged in value, so typing the
  // original value back does not leave the form dirty.
  function normalizeDraft() {
    draft.formats.forEach((format) => {
      format.lengths.forEach((item) => {
        const text = String(item.characters).trim();
        if (/^\d+$/.test(text)) item.characters = Number(text);
      });
    });
  }

  function validate() {
    if (!draft) return null;
    normalizeDraft();
    const c = copy();
    for (const format of draft.formats) {
      if (!format.style.trim()) {
        return showError(fill(c.responseStyleBlank, { format: formatName(format, c) }));
      }
      for (const item of format.lengths) {
        const value = item.characters;
        if (!Number.isInteger(value) || value < 1 || value > 10000) {
          return showError(
            fill(c.responseLengthInvalid, { format: formatName(format, c), length: lengthName(item.length, c) }),
          );
        }
      }
    }
    const error = document.getElementById("response-settings-error");
    error.hidden = true;
    error.textContent = "";
    return null;
  }

  function showError(message) {
    const error = document.getElementById("response-settings-error");
    error.textContent = message;
    error.hidden = false;
    const failure = new Error(message);
    failure.responseSettings = true;
    throw failure;
  }

  async function load() {
    if (loading) await loading;
    loading = (async () => {
      const value = await backend.invoke("get_response_settings");
      if (dirty()) {
        // Follow a change made through the Conversation style setting only when
        // the response type itself has not been edited here.
        if (draft.selected_format === saved.selected_format) {
          if (draft.selected_format !== value.selected_format) {
            draft.selected_format = value.selected_format;
            saved.selected_format = value.selected_format;
            render();
          }
        }
        return;
      }
      saved = clone(value);
      draft = clone(value);
      render();
    })();
    try {
      await loading;
    } finally {
      loading = null;
    }
  }

  async function save() {
    if (!draft) return false;
    validate();
    if (!dirty()) return false;
    const value = await backend.invoke("save_response_settings", { response: clone(draft) });
    saved = clone(value);
    draft = clone(value);
    render();
    return true;
  }

  function translate() {
    render();
  }

  return { load, save, validate, translate, dirty };
}
