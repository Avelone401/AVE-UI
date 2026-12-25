import { derived, get, writable } from "svelte/store";
import yaml from "js-yaml";
import { formatPercent } from "../../utils/percent.ts";

const _locale = writable("en");
const _messages = writable<Record<string, any>>({});

/** Folders with a file per language, the texts of a namespace are used as `namespace.key`. */
const _sources: { folder: string; namespace?: string }[] = [{ folder: "./translations" }];
const _loadedFiles = new Set<string>();
/** Languages in use or being loaded, the texts added later are needed on them too. */
const _requestedLocales = new Set<string>();

function translate(locale: string, key: string, vars: Record<string, string> = {}) {
  // Let's throw some errors if we're trying to use keys/locales that don't exist.
  // We could improve this by using Typescript and/or fallback values.
  if (!key) throw new Error("no key provided to $t()");
  if (!locale) throw new Error(`no translation for key "${key}"`);

  // Grab the translation from the translations object.
  // Support nested keys like "profile.log_out"
  const keys = key.split(".");
  let text = get(_messages)[locale];
  for (const k of keys) {
    text = text?.[k];
  }

  if (!text) {
    console.error(`no translation found for ${locale}.${key}`);
    // Try fallback to English
    let fallback = get(_messages)["en"];
    for (const k of keys) {
      fallback = fallback?.[k];
    }
    text = fallback || key;
  }

  if (typeof text !== "string") {
    console.error(`translation for ${locale}.${key} is not a string`);
    text = key;
  }

  // Replace any passed in variables in the translation string.
  Object.entries(vars).map(([k, v]) => {
    text = text.replaceAll(`{{${k}}}`, v);
  });

  return text;
}

// the texts already on screen change too when their file arrives
export const t = derived(
  [_locale, _messages],
  ([locale]) => (key: string, vars?: Record<string, string>) => translate(locale, key, vars),
);

/** Goes from 0 to 100, see {@link formatPercent} */
export const percent = derived(
  _locale,
  (locale) => (value: number) => formatPercent(value, locale),
);

async function loadLocale(locale: string) {
  _requestedLocales.add(locale);
  await Promise.all(_sources.map(async ({ folder, namespace }) => {
    const file = `${folder}/${locale}.yml`;
    // If the file is already loaded, don't load it again
    if (_loadedFiles.has(file)) {
      return;
    }
    const res = await fetch(file);
    const text = await res.text();
    const messages = yaml.load(text) as Record<string, any>;
    _messages.update((m) => ({
      ...m,
      [locale]: { ...m[locale], ...(namespace ? { [namespace]: messages } : messages) },
    }));
    _loadedFiles.add(file);
  }));
}

/** For the widgets that show parts of other widget, with the texts that these parts need. */
export async function addMessages(folder: string, namespace: string): Promise<void> {
  if (!_sources.some((source) => source.namespace === namespace)) {
    _sources.push({ folder, namespace });
  }
  await Promise.all([..._requestedLocales].map((locale) => loadLocale(locale)));
}

// Load the default locale in the background
loadLocale("en");

export const locale = {
  subscribe: _locale.subscribe,

  get value() {
    return get(_locale);
  },

  async set(newLocale: string) {
    await loadLocale(newLocale);
    _locale.set(newLocale);
    // the upper case of some letters depends on the language of the page
    document.documentElement.lang = newLocale;
  },
};

export function setMessages(newMessages: Record<string, any>) {
  _messages.set(newMessages);
}
