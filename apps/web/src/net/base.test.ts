import { describe, expect, it } from "vitest";
import { appUrl, wsUrl } from "./base";

describe("app-relative URLs", () => {
  it("drops leading slashes so paths stay under the observer's folder", () => {
    expect(appUrl("/v1/world", "./")).toBe("./v1/world");
    expect(appUrl("models/human.glb", "./")).toBe("./models/human.glb");
  });

  it("builds the stream URL below a /live/ prefix with the page's scheme", () => {
    expect(wsUrl("v1/world/stream", { href: "https://srishti.example.com/live/" }, "./")).toBe(
      "wss://srishti.example.com/live/v1/world/stream",
    );
    expect(wsUrl("v1/world/stream", { href: "http://127.0.0.1:8080/" }, "./")).toBe("ws://127.0.0.1:8080/v1/world/stream");
  });
});
