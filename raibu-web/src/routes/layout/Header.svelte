<script lang="ts">
	import { space } from '$lib/utils';
	import type { ActionReturn } from 'svelte/action';
	import { Accordion, Dialog, Separator } from 'bits-ui';
	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import StandardDialogOverlay from '$lib/components/dialog/StandardDialogOverlay.svelte';
	import { fly, slide } from 'svelte/transition';
	import { quintOut } from 'svelte/easing';
	import Dropdown from '$lib/components/dropdown/Dropdown.svelte';
	import DropdownItem from '$lib/components/dropdown/DropdownItem.svelte';
	import DropdownSeparator from '$lib/components/dropdown/DropdownSeparator.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import StandardDialog from '$lib/components/dialog/Dialog.svelte';
	import LoginForm from './LoginForm.svelte';
	import RequestResetPasswordForm from './RequestResetPasswordForm.svelte';
	import TopAlert from './TopAlert.svelte';
	import { useConvexClient, useQuery } from 'convex-svelte';
	import { api } from '../../convex/_generated/api';
	import type { FunctionReturnType } from 'convex/server';
	import type { Infer } from 'convex/values';
	import type { VSessionToken } from '../../convex/user/session';
	import { setSessionToken } from '$lib/session/session.svelte';
	import { toasterContext } from '$lib/components/toaster/ToastState.svelte';

	const toast = toasterContext.get();

	const convexClient = useConvexClient();

	const {
		session,
		sessionToken
	}: {
		session:
			| NonNullable<FunctionReturnType<typeof api.user.session.session>['session']>
			| undefined;
		sessionToken: Infer<VSessionToken> | undefined;
	} = $props();
	const componentId = $props.id();

	const topAlert = useQuery(api.siteConfig.index.topAlertMessage, {});

	const subscription = $derived(session?.user?.customer?.subscription ?? null);

	const stickyHeader = (node: HTMLElement): ActionReturn => {
		const maxYOffsetPx = space(18);

		let lastScrollFromTopPx = 0;
		let currentYOffsetPx = lastScrollFromTopPx;
		const scrollListener = () => {
			const difference = lastScrollFromTopPx - window.scrollY;
			lastScrollFromTopPx = window.scrollY;

			const newTotal = currentYOffsetPx + difference;
			if (newTotal > 0) {
				currentYOffsetPx = 0;
			} else if (newTotal < -maxYOffsetPx) {
				currentYOffsetPx = -maxYOffsetPx;
			} else {
				currentYOffsetPx = newTotal;
			}

			node.style.setProperty('--y-offset', `${currentYOffsetPx}px`);
		};

		window.addEventListener('scroll', scrollListener, {
			passive: true
		});

		return {
			destroy: () => {
				window.removeEventListener('scroll', scrollListener);
				node.style.setProperty('--y-offset', null);
			}
		};
	};

	const signOut = () => {
		if (sessionToken === undefined) return;

		toast.promise(
			convexClient
				.mutation(api.user.account.signout, { sessionToken })
				.then(() => setSessionToken(undefined)),
			{ loading: 'Signing out...', error: 'An unexpected error occurred. Please try again.' }
		);
	};

	type LayoutEntry = { name: string; href: string; contents?: LayoutEntry[] };
	let layout: LayoutEntry[] = $derived([
		{ name: 'Home', href: '/' },
		{ name: 'About', href: '/#about' },
		{ name: 'Team', href: '/#team-carousel-heading' },
		...(session?.user?.attributes?.isAdmin
			? [
					{
						name: 'Admin',
						href: '/admin',
						contents: [
							{ name: 'Overview', href: '/admin' },
							{ name: 'Users', href: '/admin/users' },
							{ name: 'Servers', href: '/admin/servers' },
							{ name: 'Streams', href: '/admin/streams' }
						]
					}
				]
			: []),
		...(session !== undefined
			? [
					{
						name: 'User',
						href: '/user',
						contents: [
							{ name: 'Dashboard', href: '/user' },
							{ name: 'Streams', href: '/user/streams' },
							subscription === null
								? { name: 'Checkout', href: '/user/checkout' }
								: { name: 'Billing', href: '/user/billing' }
						]
					}
				]
			: [])
	]);

	let a = 0;
</script>

<header
	class={[
		'sticky top-0 z-10 w-full translate-y-[var(--y-offset)] bg-neutral-700',
		page.state.currentOpenModal === 'navDrawer' && 'z-70'
	]}
	use:stickyHeader
>
	<div class="bg-secondary-400/60 h-18 flex w-full items-center justify-between gap-4 p-4 px-6">
		<h1 id="top-heading">
			<a href="/" class="link font-jp text-2xl font-semibold tracking-tight sm:text-4xl">ライブ</a>
		</h1>

		<nav aria-labelledby="main-navigation-{componentId}">
			<h2 class="sr-only" id="main-navigation-{componentId}">Main Navigation</h2>
			<ul class="hidden items-center gap-6 font-medium tracking-tight sm:flex">
				{#each layout as entry (entry.name)}
					{#if entry.name === 'User'}
						<li>
							<Dropdown>
								{@render avatar(session!.user)}

								{#snippet items()}
									{#each entry.contents! as childEntry (childEntry.name)}
										<DropdownItem
											onSelect={() => {
												void goto(childEntry.href);
											}}
										>
											{childEntry.name}
										</DropdownItem>
									{/each}

									<DropdownSeparator />
									<DropdownItem onSelect={signOut}>
										<Icon class="fa-solid fa-right-from-bracket" />
										Sign Out
									</DropdownItem>
								{/snippet}
							</Dropdown>
						</li>
					{:else}
						<li>
							<a class="link" href={entry.href}>{entry.name}</a>
						</li>
					{/if}
				{/each}
				{#if session === undefined}
					<li>
						<a class="button button-invert flex-center whitespace-nowrap" href="/signup">
							Sign up
						</a>
					</li>
					<li class="-ml-4">
						{@render loginDialog()}
					</li>
				{/if}
			</ul>

			<Dialog.Root
				bind:open={
					() => page.state.currentOpenModal === 'navDrawer',
					(newOpen) => {
						goto(page.url, {
							noScroll: true,
							keepFocus: true,
							state: {
								...page.state,
								currentOpenModal: newOpen ? 'navDrawer' : undefined
							}
						});
					}
				}
			>
				<Dialog.Trigger class="text-xl outline-offset-4 sm:hidden">
					<Icon
						class="fa-solid fa-bars text-neutral-200"
						label={page.state.currentOpenModal === 'navDrawer' ? 'Close menu' : 'Open menu'}
					/>
				</Dialog.Trigger>
				<Dialog.Portal>
					<Dialog.Overlay forceMount>
						{#snippet child({ props, open })}
							<StandardDialogOverlay {open} classes="z-9!" {...props} />
						{/snippet}
					</Dialog.Overlay>

					<Dialog.Content forceMount>
						{#snippet child({ props, open })}
							{#if open}
								<div
									{...props}
									class="top-18 fixed inset-0 left-auto z-10 flex w-full max-w-96 flex-col justify-between bg-neutral-700 p-4 text-lg font-semibold"
									transition:fly={{
										x: '100%',
										duration: 200,
										easing: quintOut,
										opacity: 1
									}}
								>
									<div>
										{#if session !== undefined}
											<div class="px-2 pb-4">
												<button class="w-full">
													<a href="/user">
														{@render avatar(session.user, true)}
													</a>
													<p class="mt-2 w-3/4 truncate text-left text-sm">
														{session.user.email}
													</p>
												</button>
												<button
													class="link flex w-full items-center gap-2 text-sm text-neutral-100/50"
													onclick={signOut}
												>
													<i class="fa-solid fa-right-from-bracket" aria-hidden="true"></i>
													Sign out
												</button>
											</div>

											<Separator.Root class="mb-4 h-px w-full bg-neutral-100/10" />
										{/if}

										<nav class="px-2">
											{#snippet item(entry: LayoutEntry)}
												<Accordion.Item value={entry.name} class="pb-4" role="treeitem">
													<Accordion.Header>
														{#if entry.contents === undefined}
															<a
																href={entry.href}
																class="link"
																data-sveltekit-replacestate
																onclick={() => {
																	goto(page.url, {
																		noScroll: true,
																		keepFocus: true,
																		state: {
																			...page.state,
																			currentOpenModal: undefined
																		}
																	});
																}}
															>
																{entry.name}
															</a>
														{:else}
															<Accordion.Trigger class="[&[data-state=open]>i]:rotate-180">
																{entry.name}
																<i
																	class="fa-solid fa-chevron-up text-xs ease-out motion-safe:transition-transform"
																	aria-hidden="true"
																></i>
															</Accordion.Trigger>
														{/if}
													</Accordion.Header>

													{#if entry.contents !== undefined}
														<Accordion.Content forceMount>
															{#snippet child({ props, open })}
																{#if open}
																	<div
																		{...props}
																		class="pl-4 pt-2 text-base"
																		transition:slide={{ duration: 300, easing: quintOut }}
																	>
																		{#each entry.contents! as childEntry}
																			{@render item(childEntry)}
																		{/each}
																	</div>
																{/if}
															{/snippet}
														</Accordion.Content>
													{/if}
												</Accordion.Item>
											{/snippet}

											<Accordion.Root type="single" role="tree">
												{#each layout as entry (entry.name)}
													{@render item(entry)}
												{/each}
											</Accordion.Root>
										</nav>
									</div>

									<div>
										{#if session === undefined}
											<Separator.Root class="mb-6 h-px bg-neutral-100/10" />

											<div class="flex gap-3">
												<a class="button button-invert !text-xs" href="/signup">Sign up</a>
												{@render loginDialog(true)}
											</div>
										{/if}
									</div>
								</div>
							{/if}
						{/snippet}
					</Dialog.Content>
				</Dialog.Portal>
			</Dialog.Root>
		</nav>

		{#if topAlert.data !== undefined && topAlert.data.option !== null}
			<div class="absolute inset-x-0 top-full">
				<TopAlert topAlert={topAlert.data.option} />
			</div>
		{/if}
	</div>
</header>

{#snippet avatar(user: NonNullable<typeof session>['user'], drawer: boolean = false)}
	<div
		class={[
			'flex-center bg-primary-500 size-10 rounded-full border-2 border-transparent text-xl font-semibold uppercase leading-none text-neutral-200',
			drawer && 'border-primary-300 size-14 text-2xl'
		]}
	>
		{user.email[0]}
	</div>
{/snippet}

{#snippet loginDialog(small: boolean = false)}
	<StandardDialog
		key="login"
		searchParam="login"
		title="Login"
		dialogClasses="sm:max-w-md overflow-hidden"
		class={['button', small && 'text-xs!']}
		onclick={small
			? (event) => {
					event.preventDefault();

					const url = new URL(page.url);
					url.searchParams.set('login', 'true');

					goto(page.url, {
						noScroll: true,
						keepFocus: true,
						replaceState: true,
						state: {
							...page.state,
							currentOpenModal: 'login'
						}
					});
				}
			: undefined}
	>
		Log in
		{#snippet content(openWithAutoFocusAttachment)}
			<div class="grid h-full min-h-72 w-full grid-cols-1 grid-rows-1">
				{#if page.state.loginDialogState !== 'resetPassword'}
					<LoginForm {openWithAutoFocusAttachment} />
				{:else}
					<RequestResetPasswordForm {openWithAutoFocusAttachment} />
				{/if}
			</div>
		{/snippet}
	</StandardDialog>
{/snippet}
