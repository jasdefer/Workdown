// What the header's view navigation lists, in order: a view on its own,
// or a section holding the views that name it.
//
// The order is the one `views.yaml` gives the views. A section stands
// where its first view stands and lists its views in file order; they
// need not be adjacent in the file. Names are compared exactly — core
// has already trimmed them and refused a blank one.

import type { ViewSummary } from '$lib/api/generated/ViewSummary';

export type ViewNavEntry =
	| { type: 'view'; view: ViewSummary }
	| { type: 'section'; name: string; views: ViewSummary[] };

/** The navigation's entries for the configured views, in file order. */
export function viewNavEntries(views: ViewSummary[]): ViewNavEntry[] {
	const entries: ViewNavEntry[] = [];
	const sections = new Map<string, ViewSummary[]>();
	for (const view of views) {
		if (view.section === null) {
			entries.push({ type: 'view', view });
			continue;
		}
		const members = sections.get(view.section);
		if (members !== undefined) {
			members.push(view);
			continue;
		}
		const firstMembers = [view];
		sections.set(view.section, firstMembers);
		entries.push({ type: 'section', name: view.section, views: firstMembers });
	}
	return entries;
}

/** The section names in use, in the order the navigation shows them. */
export function sectionNames(views: ViewSummary[]): string[] {
	const names: string[] = [];
	for (const view of views) {
		if (view.section !== null && !names.includes(view.section)) names.push(view.section);
	}
	return names;
}
