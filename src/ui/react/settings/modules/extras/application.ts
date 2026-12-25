import { settings } from "../../state/mod";

/**
 * Gets the streaming mode setting
 */
export function getStreamingMode(): boolean {
  return settings.value.streamingMode;
}

/**
 * Sets the streaming mode setting
 */
export function setStreamingMode(streamingMode: boolean) {
  settings.value = {
    ...settings.value,
    streamingMode,
  };
}
