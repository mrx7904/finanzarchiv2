import { describe, expect, it } from "vitest";
import { installerOf } from "./release.mjs";

describe("the release", () => {
  it("finds the installer of its version", () => {
    expect(installerOf(["Finanzarchiv 2_0.1.0_x64-setup.exe", "Finanzarchiv 2_0.1.0_x64-setup.exe.sig"], "0.1.0", ".exe")).toEqual(["Finanzarchiv 2_0.1.0_x64-setup.exe"]);
  });

  it("takes no installer of a version that only contains its own", () => {
    expect(installerOf(["Finanzarchiv 2_10.1.0_aarch64.dmg", "Finanzarchiv 2_0.1.01_aarch64.dmg"], "0.1.0", ".dmg")).toEqual([]);
  });
});
