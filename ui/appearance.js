export function applyReading(root, size, timestamps) {
  const pixels = [14,16,18,20,22].includes(Number(size)) ? Number(size) : 16;
  root.style?.setProperty?.("--reading-size", pixels + "px");
  root.dataset.timestamps = String(timestamps !== "false");
}

// Keep the select as the settings draft's value and the compact layout fallback.
export function segment(select) {
  const group = document.createElement("div");
  group.className = "appearance-segments";
  group.setAttribute("role","group");
  group.setAttribute("aria-labelledby", select.getAttribute("aria-labelledby"));
  const buttons = Array.from(select.options, option => {
    const button = document.createElement("button");
    button.type = "button";
    button.onclick = () => {
      select.value = option.value;
      select.dispatchEvent(new Event("change", { bubbles:true }));
    };
    return button;
  });
  group.append(...buttons);
  select.after(group);
  function paint() {
    buttons.forEach((button, i) => {
      button.textContent = select.options[i].text;
      button.setAttribute("aria-pressed", String(select.selectedIndex === i));
    });
  }
  select.addEventListener("change", paint);
  paint();
  return paint;
}
