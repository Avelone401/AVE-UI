import assert from "node:assert/strict";
import { test } from "node:test";
import type { MediaDevice, MediaDeviceType } from "@seelen-ui/lib/types";
import { getDeviceUses, joinDevices } from "./devices.ts";

function endpoint(type: "input" | "output", name: string): MediaDevice {
  return {
    id: `${type}: ${name}`,
    name,
    type: type as MediaDeviceType,
    isDefaultMultimedia: false,
    isDefaultCommunications: false,
    sessions: [],
    volume: 1,
    muted: false,
  };
}

function join(outputs: string[], inputs: string[]) {
  const devices = joinDevices(
    outputs.map((name) => endpoint("output", name)),
    inputs.map((name) => endpoint("input", name)),
  );
  return devices.map(({ name, output, input }) => [name, output?.name ?? null, input?.name ?? null]);
}

test("a headset is one device with an output and an input", () => {
  assert.deepEqual(join(["KZ (Realtek(R) Audio)"], ["KZ (Realtek(R) Audio)"]), [
    ["KZ", "KZ (Realtek(R) Audio)", "KZ (Realtek(R) Audio)"],
  ]);
});

test("sides with a different name are joined by the name of the hardware", () => {
  assert.deepEqual(join(["Hoparlör (Realtek(R) Audio)"], ["Mikrofon Dizisi (Realtek(R) Audio)"]), [
    ["Realtek(R) Audio", "Hoparlör (Realtek(R) Audio)", "Mikrofon Dizisi (Realtek(R) Audio)"],
  ]);
});

test("nothing is guessed if several devices share the hardware", () => {
  const speakers = "Hoparlör (Realtek(R) Audio)";
  const headphones = "Kulaklık (Realtek(R) Audio)";
  const microphone = "Mikrofon (Realtek(R) Audio)";
  assert.deepEqual(join([speakers, headphones], [microphone]), [
    ["Hoparlör", speakers, null],
    ["Kulaklık", headphones, null],
    ["Mikrofon", null, microphone],
  ]);
});

test("an exact name is joined before the hardware is compared", () => {
  assert.deepEqual(
    join(
      ["Speaker (Realtek(R) Audio)", "Hoparlör (Steam Streaming Microphone)", "KZ (Realtek(R) Audio)"],
      ["KZ (Realtek(R) Audio)", "Mikrofon (Steam Streaming Microphone)"],
    ),
    [
      ["Speaker", "Speaker (Realtek(R) Audio)", null],
      [
        "Steam Streaming Microphone",
        "Hoparlör (Steam Streaming Microphone)",
        "Mikrofon (Steam Streaming Microphone)",
      ],
      ["KZ", "KZ (Realtek(R) Audio)", "KZ (Realtek(R) Audio)"],
    ],
  );
});

test("two equal headsets are two devices", () => {
  const name = "Headset (USB Audio)";
  assert.deepEqual(join([name, name], [name, name]), [[name, name, name], [name, name, name]]);
});

test("a name without hardware is joined only with the same name", () => {
  assert.deepEqual(join(["Monitör"], ["Webcam"]), [["Monitör", "Monitör", null], ["Webcam", null, "Webcam"]]);
});

test("devices with the same name are told apart by their hardware", () => {
  assert.deepEqual(join(["Hoparlör (Steam Speakers)", "Hoparlör (HDMI)", "KZ (HDMI)"], []), [
    ["Steam Speakers", "Hoparlör (Steam Speakers)", null],
    ["Hoparlör (HDMI)", "Hoparlör (HDMI)", null],
    ["KZ", "KZ (HDMI)", null],
  ]);
});

test("the label of a side counts as taken, even if its device has another name", () => {
  const names = join(
    ["Hoparlör (Steam Speakers)", "Hoparlör (Steam Microphone)"],
    ["Mikrofon (Steam Microphone)"],
  ).map(([name]) => name);
  assert.deepEqual(names, ["Steam Speakers", "Steam Microphone"]);
});

test("the full name has the ones that Windows gives to both sides", () => {
  const fullName = (output: string, input: string) =>
    joinDevices([endpoint("output", output)], [endpoint("input", input)])[0]!.fullName;
  assert.equal(fullName("KZ (USB)", "KZ (USB)"), "KZ (USB)");
  assert.equal(fullName("Hoparlör (USB)", "Mikrofon (USB)"), "Hoparlör (USB), Mikrofon (USB)");
});

test("the id of a device is the one of its output, or of its input", () => {
  const devices = joinDevices([endpoint("output", "A")], [endpoint("input", "A"), endpoint("input", "B")]);
  assert.deepEqual(devices.map((device) => device.id), ["output: A", "input: B"]);
});

test("a click makes the device the default of what its button is for", () => {
  const [device] = joinDevices([endpoint("output", "A")], [endpoint("input", "A")]);
  assert.deepEqual(getDeviceUses(device!), [
    { use: "media", id: "output: A", isActive: false, roles: ["multimedia", "console"] },
    { use: "calls", id: "output: A", isActive: false, roles: ["communications"] },
    { use: "microphone", id: "input: A", isActive: false, roles: ["multimedia", "console", "communications"] },
  ]);
});

test("a device in use has nothing left to set", () => {
  const output = { ...endpoint("output", "A"), isDefaultMultimedia: true, isDefaultCommunications: true };
  const [device] = joinDevices([output], []);
  const [media, calls] = getDeviceUses(device!);
  assert.deepEqual([media!.isActive, media!.roles], [true, []]);
  assert.deepEqual([calls!.isActive, calls!.roles], [true, []]);
});

test("a microphone used only for calls is active, and can be set for the rest", () => {
  const input = { ...endpoint("input", "A"), isDefaultCommunications: true };
  const [device] = joinDevices([], [input]);
  const microphone = getDeviceUses(device!)[2]!;
  assert.deepEqual([microphone.isActive, microphone.roles], [true, ["multimedia", "console"]]);
});

test("the uses that a device can't have have no id", () => {
  const [speakers] = joinDevices([endpoint("output", "A")], []);
  assert.deepEqual(getDeviceUses(speakers!).map(({ id }) => id), ["output: A", "output: A", null]);
  const [webcam] = joinDevices([], [endpoint("input", "A")]);
  assert.deepEqual(getDeviceUses(webcam!).map(({ id }) => id), [null, null, "input: A"]);
});
