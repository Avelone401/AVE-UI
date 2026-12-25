import { invoke, SeelenCommand } from "@seelen-ui/lib";
import type { HelperProgram } from "@seelen-ui/lib/types";
import { getLaunch } from "libs/ui/helperPrograms.ts";

import { settings } from "../../state/mod.ts";

export function getPrograms(): HelperProgram[] {
  return settings.value.helperPrograms;
}

export function addProgram(program: HelperProgram) {
  setPrograms([...getPrograms(), program]);
}

export function changeProgram(id: string, changes: Partial<Omit<HelperProgram, "id">>) {
  setPrograms(getPrograms().map((program) => program.id === id ? { ...program, ...changes } : program));
}

export function removeProgram(id: string) {
  setPrograms(getPrograms().filter((program) => program.id !== id));
}

export function launch(program: HelperProgram): Promise<void> {
  return invoke(SeelenCommand.Run, getLaunch(program));
}

/** Returns the freed bytes. */
export function freeMemory(): Promise<number> {
  return invoke(SeelenCommand.FreeSystemMemory);
}

function setPrograms(helperPrograms: HelperProgram[]) {
  settings.value = { ...settings.value, helperPrograms };
}
