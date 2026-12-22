import { fireEvent, render } from "@testing-library/react";
import { expect, it } from "vitest";
import { reuseChatMessages, useChatScroll } from "./useChatScroll";

function List({ content }: { content: string }) {
  const scroll = useChatScroll([{ role: "assistant", content }]);
  return <div {...scroll}>{content}</div>;
}

it("leaves earlier messages in view until the reader scrolls back down", () => {
  const { container, rerender } = render(<List content="one" />);
  const list = container.firstElementChild as HTMLDivElement;
  Object.defineProperties(list, {
    clientHeight: { value: 320 },
    scrollHeight: { value: 900 },
  });
  list.scrollTop = 120;
  fireEvent.scroll(list);
  rerender(<List content="two" />);
  expect(list.scrollTop).toBe(120);
  list.scrollTop = 575;
  fireEvent.scroll(list);
  rerender(<List content="three" />);
  expect(list.scrollTop).toBe(list.scrollHeight);
});

it("detects a rolling transcript even when the number of bubbles stays the same", () => {
  const messages = [{ role: "assistant" as const, content: "first" }];
  expect(reuseChatMessages(messages, [{ ...messages[0] }])).toBe(messages);
  const next = [{ ...messages[0], content: "next" }];
  expect(reuseChatMessages(messages, next)).toBe(next);
});
