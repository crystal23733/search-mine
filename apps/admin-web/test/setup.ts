import { cleanup } from "@testing-library/preact";
import { afterEach } from "vitest";

afterEach(cleanup);
// jsdom has no modal behaviour; focus and Escape are tested in a real browser.
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function () {
  this.open = false;
};
