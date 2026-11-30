import { describe, expect, it } from 'vitest';
import type { ViewSummary } from '$lib/api/generated/ViewSummary';
import { sectionNames, viewNavEntries } from './viewNavEntries';

function view(id: string, section: string | null = null): ViewSummary {
	return { id, title: null, kind: 'table', section };
}

/** The entries as short strings: a view's id, or `Section[id, id]`. */
function shape(views: ViewSummary[]): string[] {
	return viewNavEntries(views).map((entry) =>
		entry.type === 'view'
			? entry.view.id
			: `${entry.name}[${entry.views.map((member) => member.id).join(', ')}]`
	);
}

describe('viewNavEntries', () => {
	it('lists views without a section on their own, in file order', () => {
		expect(shape([view('board'), view('tree')])).toEqual(['board', 'tree']);
	});

	it('puts a section where its first view stands', () => {
		expect(shape([view('board'), view('stats', 'Charts'), view('tree')])).toEqual([
			'board',
			'Charts[stats]',
			'tree'
		]);
	});

	it('gathers the views of a section that are not adjacent in the file', () => {
		expect(
			shape([view('bars', 'Charts'), view('board'), view('stats', 'Charts'), view('tree')])
		).toEqual(['Charts[bars, stats]', 'board', 'tree']);
	});

	it('keeps sections apart whose names differ only in case', () => {
		expect(shape([view('bars', 'Charts'), view('stats', 'charts')])).toEqual([
			'Charts[bars]',
			'charts[stats]'
		]);
	});

	it('is empty without views', () => {
		expect(viewNavEntries([])).toEqual([]);
	});
});

describe('sectionNames', () => {
	it('names each section once, in navigation order', () => {
		expect(
			sectionNames([
				view('plan', 'Planning'),
				view('board'),
				view('bars', 'Charts'),
				view('gantt', 'Planning')
			])
		).toEqual(['Planning', 'Charts']);
	});
});
