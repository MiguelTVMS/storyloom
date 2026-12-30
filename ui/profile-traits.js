import TRAIT_CHOICES from "./data/profile-traits.json" with { type: "json" };

// `key` is the saved field, `id` the form control and `label` the i18n string.
export const TRAITS = [
  { key: "age", id: "profile-age", label: "age" },
  { key: "gender", id: "profile-gender", label: "gender" },
  { key: "height", id: "profile-height", label: "height" },
  { key: "weight", id: "profile-weight", label: "weight" },
  { key: "build", id: "profile-build", label: "build" },
  { key: "skin_tone", id: "profile-skin-tone", label: "skinTone" },
  { key: "hair_color", id: "profile-hair-color", label: "hairColor" },
  { key: "hair_style", id: "profile-hair-style", label: "hairStyle" },
  { key: "eye_color", id: "profile-eye-color", label: "eyeColor" },
  { key: "face", id: "profile-face", label: "face" },
  { key: "ancestry", id: "profile-ancestry", label: "ancestry" },
  { key: "facial_hair", id: "profile-facial-hair", label: "facialHair" },
  { key: "eyebrows", id: "profile-eyebrows", label: "eyebrows" },
  { key: "nose", id: "profile-nose", label: "nose" },
  { key: "lips", id: "profile-lips", label: "lips" },
  { key: "glasses", id: "profile-glasses", label: "glasses" },
  { key: "outfit", id: "profile-outfit", label: "outfit" },
  { key: "distinguishing_features", id: "profile-distinguishing", label: "distinguishing" },
];

export const PHYSICAL_FIELDS = [...TRAITS, { key: "physical_features", id: "profile-features", label: "features" }];

const AGES = [21, 65];
// Centimeters for each gender and body mass index for each build, in the order of the lists below.
const HEIGHTS = [[152, 178], [165, 193], [155, 188]];
const BODY_MASS = [[18.5, 21], [21, 25], [22, 26], [26, 30]];

export { TRAIT_CHOICES };

export function randomTraits(language, random = Math.random) {
  const choices = TRAIT_CHOICES[language] || TRAIT_CHOICES["en-US"];
  const index = (list) => Math.floor(random() * list.length);
  const between = ([min, max]) => min + random() * (max - min);
  const traits = Object.fromEntries(Object.entries(choices).map(([key, list]) => [key, list[index(list)]]));
  const height = Math.round(between(HEIGHTS[choices.gender.indexOf(traits.gender)]));
  const weight = Math.round(between(BODY_MASS[choices.build.indexOf(traits.build)]) * (height / 100) ** 2);
  return { ...traits, age: String(Math.round(between(AGES))), height: `${height} cm`, weight: `${weight} kg` };
}

function filledFacts(facts) {
  return facts
    .map((fact) => ({ ...fact, value: String(fact.value || "").trim() }))
    .filter((fact) => fact.value);
}

export const ATTRIBUTES = TRAITS.filter(t => !["outfit", "distinguishing_features"].includes(t.key));

// Only saved profiles own custom attributes. Rebuild the choices when the dialog opens.
export function reusableAttributes(profiles, order, copy) {
  const reserved = new Set(TRAITS.flatMap(t => [t.key, copy[t.label]?.toLowerCase()]));
  for (const entry of order) {
    if (entry?.name) reserved.add(entry.name.trim().toLowerCase());
  }
  const choices = new Map();
  for (const profile of profiles) {
    for (const entry of profile.appearance_attributes || []) {
      const name = entry?.name?.trim();
      const value = entry?.value?.trim();
      if (!name || !value) continue;
      const key = name.toLowerCase();
      if (reserved.has(key)) continue;
      if (!choices.has(key)) choices.set(key, { name, values: new Set() });
      choices.get(key).values.add(value);
    }
  }
  return [...choices.values()].sort((a, b) => a.name.localeCompare(b.name));
}

// Built-in attributes point to the existing profile fields. Custom ones carry their own values.
export function orderedAttributes(profile) {
  const available = new Set(ATTRIBUTES.filter(t => profile[t.key]?.trim()).map(t => t.key));
  const ordered = [];
  for (const item of profile.appearance_attributes || []) {
    if (typeof item === "string") {
      if (available.delete(item)) ordered.push(item);
    } else if (item?.name?.trim() && item.value?.trim()) {
      ordered.push({name:item.name.trim(), value:item.value.trim()});
    }
  }
  return ordered.concat([...available]);
}

export function physicalFacts(profile, copy) {
  const fields = new Map(PHYSICAL_FIELDS.map(t => [t.key, t.label]));
  const keys = [...orderedAttributes(profile), "outfit", "distinguishing_features", "physical_features"];
  return filledFacts(keys.map((key, index) => typeof key === "string" ?
    { key, label: copy[fields.get(key)], value: profile[key] } :
    { key: "custom-" + index, label: key.name, value: key.value }));
}

export function summaryFacts(profile, setups, copy) {
  if (!profile) return [];
  const physical = physicalFacts(profile, copy);
  const written = filledFacts([
    { key: "description", label: copy.description, value: profile.description },
    { key: "tone", label: copy.tone, value: profile.tone },
    { key: "story", label: copy.story, value: profile.story },
    { key: "limits", label: copy.limits, value: profile.limits },
    { key: "speaking_style", label: copy.style, value: profile.speaking_style },
    { key: "art_style", label: copy.artStyle, value: profile.art_style },
    { key: "example_lines", label: copy.examples, value: profile.example_lines },
  ]);
  if (profile.kind !== "ai") return [...physical, ...written];
  const setup = (setups || []).find((item) => item.id === profile.model_setup_id);
  const styles = { short: copy.styleShort, long: copy.styleLong };
  const scenes = { true: copy.sceneOn, false: copy.sceneOff };
  const media = { off: copy.mediaOff, sometimes: copy.mediaSometimes, most: copy.mediaMost, always: copy.mediaAlways };
  return [
    ...physical,
    ...written,
    ...filledFacts([
      { key: "model_setup_id", label: copy.modelSetup, value: setup && setup.name },
      { key: "conversation_style", label: copy.conversationStyle, value: styles[profile.conversation_style] },
      { key: "scene_descriptions", label: copy.sceneDescriptions, value: scenes[profile.scene_descriptions] },
      { key: "media_frequency", label: copy.mediaFrequency, value: media[profile.media_frequency] },
    ]),
  ];
}
