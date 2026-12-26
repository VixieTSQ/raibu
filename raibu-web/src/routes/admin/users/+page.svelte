<script lang="ts">
	import type { FunctionReturnType } from 'convex/server';
	import Table from '$lib/components/table/Table.svelte';
	import {
		ColumnSizing,
		createTable,
		getCoreRowModel,
		RowPagination,
		type ColumnDef,
		type Table as TableData
	} from '@tanstack/svelte-table';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Pagination } from 'bits-ui';
	import Icon from '$lib/components/Icon.svelte';
	import { renderComponent, renderSnippet } from '$lib/components/table/FlexRender.svelte';
	import { api } from '../../../convex/_generated/api';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import z from 'zod/v4';
	import { searchSchema } from '$lib/components/form/schemas';
	import FormManager from '$lib/components/form/FormManager.svelte';
	import Form from '$lib/components/form/Form.svelte';
	import FormTextInput from '$lib/components/form/FormTextInput.svelte';
	import FormError from '$lib/components/form/FormError.svelte';
	import UserOptions from './UserOptions.svelte';
	import AddUser from './AddUser.svelte';
	import { useStableQuery } from '$lib/convexClient';

	const session = definedSessionContext.get();

	let { data } = $props();

	const query = $derived.by(() => {
		const userPage = z.coerce
			.number()
			.pipe(z.int().nonnegative())
			.safeParse(page.url.searchParams.get('user_page')).data;

		const userSearch = page.url.searchParams.get('user_search');

		if (userSearch !== null) {
			return { type: 'search' as const, search: userSearch };
		} else if (userPage !== undefined) {
			return { type: 'page' as const, page: userPage };
		} else {
			{
				const newUrl = new URL(page.url);

				newUrl.searchParams.set('user_page', '0');
				void goto(newUrl, {
					keepFocus: true,
					noScroll: true
				});
			}

			return { type: 'page' as const, page: 0 };
		}
	});
	const users = useStableQuery(
		api.user.index.users,
		() => ({ sessionToken: session.token, query }),
		data.users
	);
	const activeQuery = $derived(users.current.query ?? query);

	const dateFormatter = new Intl.DateTimeFormat(['en-US', 'en'], {
		dateStyle: 'short',
		timeStyle: 'medium'
	});

	type Users = FunctionReturnType<typeof api.user.index.users>['page'];
	const columns: ColumnDef<Users[number]>[] = [
		{
			accessorKey: '_id',
			cell: (info) => renderSnippet(idCell, { id: info.getValue<string>() }),
			header: 'ID',
			size: 50
		},
		{
			accessorKey: 'email',
			cell: (info) => info.getValue<string>(),
			header: 'Email',
			size: 65
		},
		{
			accessorKey: 'attributes.isEmailVerified',
			cell: (info) => info.getValue<boolean>(),
			header: 'Is Verified',
			size: 35
		},
		{
			accessorKey: 'attributes.isLocked',
			cell: (info) => info.getValue<boolean>(),
			header: 'Is Locked',
			size: 30
		},
		{
			accessorKey: 'attributes.isAdmin',
			cell: (info) => info.getValue<boolean>(),
			header: 'Is Admin',
			size: 35
		},
		{
			accessorKey: '_creationTime',
			cell: (info) => dateFormatter.format(new Date(info.getValue<number>())),
			header: 'Date',
			size: 54
		},
		{
			id: 'options',
			accessorFn: (cell) => cell,
			cell: (info) => renderComponent(UserOptions, { user: info.getValue<Users[number]>() }),
			header: () => renderComponent(AddUser, {}),
			size: 12.5
		}
	];

	const table = createTable({
		_features: [RowPagination, ColumnSizing],
		get data() {
			return users.current.page ?? [];
		},
		columns,
		getCoreRowModel: getCoreRowModel(),
		manualPagination: true,
		get rowCount() {
			return users.current.count ?? 0;
		},
		state: {
			pagination: {
				get pageIndex() {
					return activeQuery.type === 'page' ? activeQuery.page : 0;
				},
				pageSize: 20
			}
		},
		onPaginationChange: (state) => {
			const pageIndex = (() => {
				if (typeof state === 'function') {
					return state({
						pageIndex: activeQuery.type === 'page' ? activeQuery.page : 0,
						pageSize: 20
					}).pageIndex;
				} else {
					return state;
				}
			})();

			const newUrl = new URL(page.url);
			newUrl.searchParams.set('user_page', `${pageIndex}`);

			void goto(newUrl, {
				keepFocus: true,
				noScroll: true
			});
		},
		defaultColumn: {
			size: 16,
			minSize: 0
		}
	});

	class TableSearchFormManager extends FormManager<typeof searchSchema> {
		constructor() {
			super(searchSchema);
		}

		protected onSuccessfulSubmit = async (data: z.output<typeof searchSchema>) => {
			if (data.search === undefined) {
				const newUrl = new URL(page.url);

				newUrl.searchParams.set('user_page', '0');
				newUrl.searchParams.delete('user_search');

				void goto(newUrl, {
					keepFocus: true,
					noScroll: true
				});
			} else {
				const newUrl = new URL(page.url);

				newUrl.searchParams.delete('user_page');
				newUrl.searchParams.set('user_search', data.search);

				void goto(newUrl, {
					keepFocus: true,
					noScroll: true
				});
			}
		};
	}
</script>

<div class="-mb-4 max-w-sm">
	<Form manager={new TableSearchFormManager()}>
		{#snippet formChildren({ isLoading, inputs, formErrors })}
			<FormTextInput
				name={inputs.search}
				type="search"
				label=""
				inputClasses="p-2! px-3!"
				{isLoading}
			/>

			<FormError class="mt-2" errors={formErrors} type="all" role="alert" />
		{/snippet}
	</Form>
</div>

<div class="max-w-max">
	<Table {table} />

	{#if activeQuery.type === 'page'}
		{@render footer({ table })}
	{/if}
</div>

{#snippet idCell({ id }: { id: string })}
	<span class="select-all">{id}</span>
{/snippet}

{#snippet footer({ table }: { table: TableData<any> })}
	<Pagination.Root
		count={table.getRowCount()}
		perPage={table.getState().pagination.pageSize}
		class="flex items-center justify-between gap-8 px-2 py-3"
	>
		{#snippet children({ pages, range })}
			<p class="text-sm text-neutral-100/75">Showing {range.start} - {range.end}</p>
			<div class="flex gap-3 text-xs font-bold">
				<Pagination.PrevButton
					class="hover:bg-primary-300/10 flex-center size-6 rounded-lg transition-transform active:scale-95"
					onclick={table.previousPage}
				>
					<Icon class="fa-solid fa-chevron-left" />
				</Pagination.PrevButton>
				{#each pages as page (page.key)}
					{#if page.type === 'ellipsis'}
						<div>...</div>
					{:else}
						<Pagination.Page
							{page}
							class="flex-center data-selected:text-secondary-300 data-selected:bg-neutral-200/80 size-6 rounded-lg transition-transform hover:bg-neutral-200/20 active:scale-95"
							onclick={() => table.setPageIndex(page.value - 1)}
						>
							{page.value}
						</Pagination.Page>
					{/if}
				{/each}
				<Pagination.NextButton
					class="hover:bg-primary-300/10 flex-center size-6 rounded-lg transition-transform active:scale-95"
					onclick={table.nextPage}
				>
					<Icon class="fa-solid fa-chevron-right" />
				</Pagination.NextButton>
			</div>
		{/snippet}
	</Pagination.Root>
{/snippet}
