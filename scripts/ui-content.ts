// Keep these checks narrow. A button can report its own operation and a preview can show
// genuine progress. The shared bar owns indeterminate waits for content.
export function uiContentProblems(source: string, message: (id: string) => string | undefined) {
  const problems: { index: number; message: string }[] = [];
  // Match attributes independently. Earlier props may contain comparisons or nested JSX.
  const attribute =
    /(?<=\s)(aria-label|aria-description|aria-valuetext|aria-roledescription|title|placeholder|alt|data-tooltip)\s*=\s*(?:\{\s*)?(?:"([^"]*)"|'([^']*)')/g;
  for (const match of source.matchAll(attribute)) {
    if (/\b(?:const|let|var)\s+$/.test(source.slice(0, match.index))) continue;
    const text = match[2] ?? match[3];
    if (/\p{L}/u.test(text))
      problems.push({ index: match.index, message: `${match[1]}="${text}" is shown without a message id` });
  }
  const placeholder =
    /<(?:div|span|p|small|li|section|main|aside|td)\b[^<>]*>\s*(?:\{\s*(?:t|translate)\(\s*["']([\w.-]+)["']\s*\)\s*\}|([^<>{}\n]+))\s*<\//g;
  for (const match of source.matchAll(placeholder)) {
    const value = match[1] ? message(match[1]) : match[2].trim();
    if (value && /^(?:Loading|Opening|Please wait)(?:\b.*(?:…|\.{3}))?$/.test(value)) {
      problems.push({ index: match.index, message: "use LoadingBar with a localized label for pending content" });
    }
  }
  for (const match of source.matchAll(
    /<(?:React\.)?Suspense\b[^<>]*\bfallback\s*=\s*(?:\{\s*)?(?:(?:t|translate)\(|["']Loading\b|<(?:Spinner|CircularProgress)\b)/g,
  )) {
    problems.push({ index: match.index, message: "use LoadingBar for a pending Suspense region" });
  }
  return problems;
}
