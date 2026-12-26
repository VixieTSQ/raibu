<script lang="ts" generics="Data">
	import { type Table } from '@tanstack/svelte-table';
	import FlexRender from './FlexRender.svelte';

	const { table }: { table: Table<Data> } = $props();
</script>

<div class="w-full max-w-max overflow-hidden rounded-lg">
	<div class="scrollbar-thin flex w-full max-w-max overflow-x-auto">
		<table
			class="bg-secondary-300 table-fixed text-sm whitespace-nowrap"
			style:width="calc(var(--spacing) * {table.getTotalSize()})"
		>
			<thead>
				{#each table.getHeaderGroups() as headerGroup (headerGroup.id)}
					<tr class="bg-secondary-400 h-12 font-medium text-neutral-100/75">
						{#each headerGroup.headers as header (header.id)}
							<th
								class="items-center truncate overflow-hidden px-4 text-left"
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
						{/each}
					</tr>
				{/each}
			</thead>
			<tbody class="text-xs">
				{#each table.getRowModel().rows as row (row.id)}
					<tr class="h-12 border-t-2 border-neutral-100/10">
						{#each row.getVisibleCells() as cell (cell.id)}
							<td class="min-w-0 items-center truncate overflow-hidden px-4 text-left">
								<FlexRender content={cell.column.columnDef.cell} context={cell.getContext()} />
							</td>
						{/each}
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</div>
