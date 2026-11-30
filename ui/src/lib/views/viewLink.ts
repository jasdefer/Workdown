// The address of a view's page. Every link and redirect to a view goes
// through here, so the id is encoded the same way everywhere.

export function viewHref(id: string): string {
	return `/views/${encodeURIComponent(id)}`;
}
