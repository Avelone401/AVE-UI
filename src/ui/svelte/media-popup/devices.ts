import type { MediaDevice } from "@seelen-ui/lib/types";

/** What the user sees as one device. Windows has an endpoint for its output and another for its input. */
export interface SoundDevice {
  /** the endpoint of its output, or of its input if it has no output */
  id: string;
  /** as short as it can be without being taken for another device */
  name: string;
  fullName: string;
  output: MediaDevice | null;
  input: MediaDevice | null;
}

export type DefaultDeviceRole = "multimedia" | "console" | "communications";

export interface DeviceUse {
  use: "media" | "calls" | "microphone";
  /** the endpoint, `null` if the device doesn't have one for this use */
  id: string | null;
  isActive: boolean;
  /** the roles that are still missing to use the device for this */
  roles: DefaultDeviceRole[];
}

export function joinDevices(outputs: MediaDevice[], inputs: MediaDevice[]): SoundDevice[] {
  const free = new Set(inputs);
  const inputOf = new Map<MediaDevice, MediaDevice>();

  function join(output: MediaDevice, input: MediaDevice) {
    inputOf.set(output, input);
    free.delete(input);
  }

  for (const output of outputs) {
    const input = [...free].find((input) => input.name === output.name);
    if (input) join(output, input);
  }

  // `Speakers (USB Audio)` and `Microphone (USB Audio)`
  const alone = outputs.filter((output) => !inputOf.has(output));
  for (const output of alone) {
    const { hardware } = parseName(output);
    const isSame = (device: MediaDevice) => hardware !== null && parseName(device).hardware === hardware;
    const [input, ...others] = [...free].filter(isSame);
    if (input && others.length === 0 && alone.filter(isSame).length === 1) join(output, input);
  }

  const devices = [
    ...outputs.map((output) => ({ id: output.id, output, input: inputOf.get(output) ?? null })),
    ...[...free].map((input) => ({ id: input.id, output: null, input })),
  ].map((device) => {
    const sides = [device.output, device.input].filter((endpoint) => endpoint !== null);
    const fullName = [...new Set(sides.map(({ name }) => name))].join(", ");
    return { ...device, fullName, sides: sides.map(parseName) };
  });

  const isUnique = (key: "label" | "hardware", value: string | null) =>
    value !== null && devices.filter(({ sides }) => sides.some((side) => side[key] === value)).length === 1;

  return devices.map(({ sides, ...device }) => {
    const { label, hardware } = sides[0]!;
    // the label of a side that is called different than the other one isn't the one of the device
    const isShared = sides.every((side) => side.label === label);
    const name = isShared && isUnique("label", label)
      ? label
      : isUnique("hardware", hardware)
      ? hardware!
      : device.fullName;
    return { ...device, name };
  });
}

/** The label depends on the language and on the side, e.g. `Speakers (USB Audio)`. */
function parseName({ name }: MediaDevice): { label: string; hardware: string | null } {
  const [, label, hardware] = /^([^(]+) \((.+)\)$/.exec(name) ?? [];
  return { label: label ?? name, hardware: hardware ?? null };
}

export function getDeviceUses({ output, input }: SoundDevice): DeviceUse[] {
  return [
    getUse("media", output, { multimedia: true }),
    getUse("calls", output, { communications: true }),
    getUse("microphone", input, { multimedia: true, communications: true }),
  ];
}

function getUse(
  use: DeviceUse["use"],
  endpoint: MediaDevice | null,
  { multimedia = false, communications = false },
): DeviceUse {
  const roles: DefaultDeviceRole[] = [];
  if (multimedia && !endpoint?.isDefaultMultimedia) roles.push("multimedia", "console");
  if (communications && !endpoint?.isDefaultCommunications) roles.push("communications");

  const isActive = !!endpoint &&
    ((multimedia && endpoint.isDefaultMultimedia) || (communications && endpoint.isDefaultCommunications));
  return { use, id: endpoint?.id ?? null, isActive, roles };
}
