// Whether delete buttons want a second click, on this device.

const KEY = "confirmDelete";
const stored = () => globalThis.localStorage?.getItem(KEY) !== "off";

export const deleting = $state({ twice: stored() });

export function chooseDeleting(twice: boolean) {
  globalThis.localStorage?.setItem(KEY, twice ? "on" : "off");
  deleting.twice = twice;
}
