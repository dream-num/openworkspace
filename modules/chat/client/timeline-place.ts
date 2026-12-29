/**
 * Remembers where someone reads in a timeline before its rows change their height, and gives back what puts them there
 * again: at the newest message when they were at it, else at the first message they see. Nothing without messages.
 */
export function holdPlace(scroller: HTMLElement): (() => void) | undefined {
  if (scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight <= 1 && scroller.scrollTop > 0) {
    return () => {
      scroller.scrollTop = scroller.scrollHeight;
    };
  }
  const top = scroller.getBoundingClientRect().top;
  const row = Array.from(scroller.querySelectorAll('[id^="message-"]')).find(
    (message) => message.getBoundingClientRect().bottom > top,
  );
  if (!row) return;
  const offset = row.getBoundingClientRect().top - top;
  return () => {
    if (scroller.contains(row))
      scroller.scrollTop += row.getBoundingClientRect().top - scroller.getBoundingClientRect().top - offset;
  };
}
