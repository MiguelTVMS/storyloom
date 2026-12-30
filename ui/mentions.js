// The selected chat can change while the composer stays mounted.
export function bindMentions(input, members) {
  const menu = document.createElement("div");
  menu.className = "mention-menu";
  menu.id = "mention-options";
  menu.hidden = true;
  menu.setAttribute("role", "listbox");
  input.parentElement.before(menu);
  input.setAttribute("aria-controls", menu.id);
  input.setAttribute("aria-autocomplete", "list");
  let index = 0;

  function close() {
    menu.hidden = true;
    input.removeAttribute("aria-activedescendant");
  }

  function highlight(next) {
    index = (next + menu.children.length) % menu.children.length;
    Array.from(menu.children).forEach((item, i) => item.setAttribute("aria-selected", String(i === index)));
    input.setAttribute("aria-activedescendant", menu.children[index].id);
  }

  function refresh() {
    close();
    if (input.selectionStart !== input.selectionEnd) return;
    const end = input.selectionStart;
    const match = input.value.slice(0, end).match(/(?:^|\s)@([\w-]*)$/);
    if (!match) return;
    const group = members();
    if (group.length < 2) return;
    const matches = group.filter(person => person.handle?.startsWith(match[1].toLowerCase()));
    if (!matches.length) return;
    menu.replaceChildren(...matches.map((person, i) => {
      const button = document.createElement("button");
      button.id = "mention-" + i;
      button.type = "button";
      button.tabIndex = -1;
      button.setAttribute("role", "option");
      button.textContent = "@" + person.handle + " · " + person.name;
      button.onmousedown = e => e.preventDefault();
      button.onclick = () => {
        input.setRangeText(person.handle + " ", end - match[1].length, end, "end");
        input.dispatchEvent(new Event("input", { bubbles:true }));
        input.focus();
        close();
      };
      return button;
    }));
    menu.hidden = false;
    highlight(0);
  }

  input.addEventListener("input", refresh);
  input.addEventListener("click", refresh);
  input.addEventListener("blur", close);
  input.addEventListener("keydown", event => {
    if (menu.hidden || event.isComposing) return;
    if (!["ArrowDown","ArrowUp","Enter","Escape","Tab"].includes(event.key)) return close();
    event.preventDefault();
    event.stopImmediatePropagation();
    if (event.key === "Escape") close();
    else if (event.key.startsWith("Arrow")) highlight(index + (event.key === "ArrowDown" ? 1 : -1));
    else menu.children[index].click();
  }, true);
}
