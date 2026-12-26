<script lang="ts">
	import FlexRender, { renderSnippet } from '$lib/components/table/FlexRender.svelte';
	import {
		ColumnSizing,
		createTable,
		getCoreRowModel,
		RowPagination,
		type ColumnDef
	} from '@tanstack/svelte-table';
	import { assert } from '$lib/utils';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import Dropdown from '$lib/components/dropdown/Dropdown.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import DropdownItem from '$lib/components/dropdown/DropdownItem.svelte';
	import DropdownSeparator from '$lib/components/dropdown/DropdownSeparator.svelte';
	import type { FunctionReturnType } from 'convex/server';
	import { api } from '../../../convex/_generated/api';
	import { useQuery } from 'convex-svelte';
	import z from 'zod/v4';
	import { definedSessionContext } from '$lib/session/session.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';

	const dateFormatter = new Intl.DateTimeFormat('en', {
		dateStyle: 'medium',
		timeStyle: 'medium'
	});

	const session = definedSessionContext.get();

	const toast = toasterContext.get();

	type InvoicesResult = FunctionReturnType<typeof api.user.customer.index.getInvoices>;

	const invoicePage = $derived(
		z.coerce
			.number()
			.pipe(z.int().nonnegative())
			.default(0)
			.parse(page.url.searchParams.get('invoice_page'))
	);
	const invoices = useQuery(api.user.customer.index.getInvoices, () => ({
		sessionToken: session.token,
		page: invoicePage
	}));

	$effect(() => {
		if (invoicePage === 0 || invoices.data === undefined || invoices.data.page.length !== 0) {
			return;
		}

		const newUrl = new URL(page.url);
		newUrl.searchParams.set('invoice_page', '0');

		void goto(newUrl, {
			keepFocus: true,
			noScroll: true
		});
	});

	type Cell = InvoicesResult['page'][number];
	const columns = [
		{
			accessorKey: 'total',
			cell: (info) => {
				const currencyFormatter = new Intl.NumberFormat('en', {
					style: 'currency',
					currency: info.row.original.currency
				});
				const amount = currencyFormatter.format(info.getValue<number>() / 100);

				return renderSnippet(amountCell, { amount, status: info.row.original.status });
			},
			size: 32,
			header: 'Amount'
		},
		{
			accessorKey: 'created',
			cell: (info) => dateFormatter.format(info.getValue<Cell['created']>()),
			header: 'Created',
			size: 54
		},
		{
			accessorKey: 'invoiceId',
			cell: (info) => renderSnippet(idCell, { id: info.getValue<Cell['invoiceId']>() }),
			header: 'ID',
			minSize: 54
		},
		{
			id: 'actions',
			cell: (info) => renderSnippet(actions, { invoice: info.row.original })
		}
	] as const satisfies ColumnDef<Cell>[];
</script>

<section class="bg-secondary-400 shadow-lg/20 rounded-lg p-4 pt-3">
	<h4 class="mb-4 text-lg font-semibold">Invoice History</h4>

	{#if invoices.data === undefined}
		<p class="sr-only">Loading</p>

		<div class="mx-2 mt-4 flex flex-col gap-2" aria-hidden="true">
			{#each { length: 4 }}
				<div class="h-5 animate-pulse rounded-lg bg-neutral-100/10 shadow"></div>
			{/each}
		</div>
	{:else}
		{@const table = createTable({
			_features: [RowPagination, ColumnSizing],
			get data() {
				return invoices.data.page;
			},
			columns,
			getCoreRowModel: getCoreRowModel(),
			manualPagination: true,
			get rowCount() {
				return invoices.data.count;
			},
			state: {
				pagination: {
					get pageIndex() {
						return invoices.data.pageIndex;
					},
					pageSize: 20
				}
			},
			onPaginationChange: (state) => {
				assert(typeof state !== 'function');

				const newUrl = new URL(page.url);
				newUrl.searchParams.set('invoice_page', `${state.pageIndex}`);

				void goto(newUrl, {
					keepFocus: true,
					noScroll: true
				});
			},
			defaultColumn: {
				size: 15,
				minSize: 0
			}
		})}

		<!-- TODO: Actually design this -->
		<div class="scrollbar-thin mx-2 flex w-full overflow-x-auto">
			<table
				class="table-fixed whitespace-nowrap text-sm"
				style:width="calc(var(--spacing) * {table.getTotalSize()})"
			>
				<thead class="border-b-2 border-neutral-100/10">
					<tr class="h-8 font-medium text-neutral-100/90">
						{#each table.getFlatHeaders() as header (header.id)}
							{#if !header.isPlaceholder}
								<th
									class="overflow-hidden truncate px-1 pt-1 text-left align-top"
									style:width="calc(var(--spacing) * {header.getSize()})"
									colspan={header.colSpan}
									rowspan={header.rowSpan}
								>
									{#if !header.isPlaceholder}
										<FlexRender
											content={header.column.columnDef.header}
											context={header.getContext()}
										/>
									{/if}
								</th>
							{/if}
						{/each}
					</tr>
				</thead>
				<tbody class="text-xs text-neutral-100/75">
					{#each table.getRowModel().rows as row (row.id)}
						<tr class="h-10">
							{#each row.getVisibleCells() as cell (cell.id)}
								<td class="min-w-0 items-center overflow-hidden truncate px-1 text-left">
									<FlexRender content={cell.column.columnDef.cell} context={cell.getContext()} />
								</td>
							{/each}
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</section>

{#snippet idCell({ id }: { id: string })}
	<div class="select-all">
		{id}
	</div>
{/snippet}

{#snippet actions({ invoice }: { invoice: Cell })}
	<div>
		<Dropdown class="focus-visible:text-primary-300 p-2 outline-0 hover:text-neutral-200" alt>
			<Icon class="fa-solid fa-ellipsis-vertical" />
			{#snippet items()}
				{#if invoice.invoicePdfUrl !== null}
					<DropdownItem
						onSelect={() => {
							if (invoice.invoicePdfUrl === null) return;

							const pseudoAnchor = document.createElement('a');
							pseudoAnchor.download = `invoice-${invoice.invoiceId}.pdf`;
							pseudoAnchor.href = invoice.invoicePdfUrl;

							document.body.appendChild(pseudoAnchor);
							pseudoAnchor.click();
							document.body.removeChild(pseudoAnchor);
						}}
					>
						<Icon class="fa-solid fa-download w-4" />
						Download invoice
					</DropdownItem>

					<DropdownSeparator />
				{/if}

				<DropdownItem
					onSelect={() => {
						void navigator.clipboard
							.writeText(invoice.invoiceId)
							.then(() => toast.success('Copied!', {}));
					}}
				>
					<Icon class="fa-solid fa-copy w-4" />
					Copy ID
				</DropdownItem>
			{/snippet}
		</Dropdown>
	</div>
{/snippet}

{#snippet amountCell({ amount, status }: { amount: string; status: 'open' | 'paid' })}
	<div class="flex items-center gap-3">
		<div>
			{amount}
		</div>

		<div>
			{#if status === 'open'}
				<span
					class="bg-pending-300 text-pending-500 py-0.75 rounded px-1.5 text-xs font-semibold tracking-tight"
				>
					Open
				</span>
			{:else}
				<span
					class="bg-happy-300 text-happy-500 py-0.75 rounded px-1.5 text-xs font-semibold tracking-tight"
				>
					Paid
				</span>
			{/if}
		</div>
	</div>
{/snippet}
