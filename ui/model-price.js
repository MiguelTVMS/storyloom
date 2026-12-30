import { conversationCopy } from "./conversation-copy.js";
import { fill } from "./i18n.js";

function dollars(usd, locale) {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: usd < 0.1 ? 4 : 3,
  }).format(usd);
}

// The price OpenRouter lists for a model, grouped by the unit it is charged in.
export function priceText(price, locale) {
  if (!price) return "";
  const c = conversationCopy(locale).price;
  if (price.variable) return c.variable;
  if (price.free) return c.free;
  const units = new Map();
  for (const charge of price.charges || []) {
    const kind = c.kinds[charge.kind];
    if (!kind || !c.units[charge.unit]) continue;
    const text = fill(kind, { amount: dollars(charge.usd, locale) });
    units.set(charge.unit, [...(units.get(charge.unit) || []), text]);
  }
  const shown = [...units].map(([unit, charges]) => fill(c.units[unit], { charges: charges.join(" / ") })).join(" + ");
  return price.from && shown ? fill(c.fromText, { price: shown }) : shown;
}
