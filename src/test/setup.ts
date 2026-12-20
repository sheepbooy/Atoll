import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach } from "vitest";
import i18n from "../i18n";

function createMemoryStorage(): Storage {
  const stores = new WeakMap<object, Map<string, string>>();
  const getStore = (target: object): Map<string, string> => {
    let map = stores.get(target);
    if (!map) {
      map = new Map<string, string>();
      stores.set(target, map);
    }
    return map;
  };
  const proto = typeof Storage !== "undefined" ? Storage.prototype : {};
  Object.defineProperties(proto, {
    length: {
      configurable: true,
      get(this: object) {
        return getStore(this).size;
      },
    },
    clear: {
      configurable: true,
      writable: true,
      value(this: object) {
        getStore(this).clear();
      },
    },
    getItem: {
      configurable: true,
      writable: true,
      value(this: object, key: string) {
        const map = getStore(this);
        return map.has(key) ? map.get(key)! : null;
      },
    },
    key: {
      configurable: true,
      writable: true,
      value(this: object, index: number) {
        return Array.from(getStore(this).keys())[index] ?? null;
      },
    },
    removeItem: {
      configurable: true,
      writable: true,
      value(this: object, key: string) {
        getStore(this).delete(key);
      },
    },
    setItem: {
      configurable: true,
      writable: true,
      value(this: object, key: string, value: string) {
        getStore(this).set(String(key), String(value));
      },
    },
  });
  return Object.create(proto) as Storage;
}

if (typeof window !== "undefined" && typeof window.localStorage?.clear !== "function") {
  const memoryStorage = createMemoryStorage();
  Object.defineProperty(window, "localStorage", {
    value: memoryStorage,
    configurable: true,
    writable: true,
  });
  Object.defineProperty(globalThis, "localStorage", {
    value: memoryStorage,
    configurable: true,
    writable: true,
  });
}

beforeEach(async () => {
  window.localStorage.clear();
  await i18n.changeLanguage("en");
  document.documentElement.lang = "en";
});

afterEach(cleanup);
