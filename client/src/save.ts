/** The part of an artifact page's runtime that this game uses. Absent everywhere else. */
type Downloads = { save(r: { filename: string; data: Blob }): Promise<{ status: string }> }
type Host = { use(name: string): Promise<unknown> }

const host = (self as unknown as { claude?: Host }).claude
// asked for at start, so the answer is there when somebody clicks
const downloads: Promise<Downloads | null> = host?.use
  ? host.use('downloads').then(
      (d) => d as Downloads | null,
      () => null,
    )
  : Promise.resolve(null)

const WHY: Record<string, string> = {
  declined: 'Not saved',
  rate_limited: 'One at a time. Try again in a moment',
  host_unavailable: 'This app cannot save files. Open the page in a browser',
}

/** Hand a file to the player. Returns what to tell them. */
export async function saveFile(filename: string, data: Blob): Promise<{ ok: boolean; say: string }> {
  if (host?.use) {
    const d = await Promise.race([downloads, new Promise<null>((r) => setTimeout(() => r(null), 4000))])
    if (!d) return { ok: false, say: 'Files cannot be saved from this page' }
    try {
      await d.save({ filename, data })
      return { ok: true, say: 'Saved' }
    } catch (e) {
      return { ok: false, say: WHY[(e as { code?: string }).code ?? ''] ?? 'Files cannot be saved from this page' }
    }
  }
  const a = document.createElement('a')
  a.href = URL.createObjectURL(data)
  a.download = filename
  a.click()
  setTimeout(() => URL.revokeObjectURL(a.href), 60_000)
  return { ok: true, say: 'Saved' }
}
