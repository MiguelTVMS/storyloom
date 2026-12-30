export const PROTECTIONS = [
  ["block_minor_profiles", "MinorProfiles", "profiles"],
  ["block_minor_images", "MinorImages", "image"],
  ["block_uncertain", "Uncertain", "shield"],
].map(([key, name, icon]) => ({ key, icon, id: key.replaceAll("_", "-"), label: "block" + name, allow: "allow" + name }));
