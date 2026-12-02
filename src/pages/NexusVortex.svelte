<script lang="ts">
    import { createEventDispatcher, onDestroy, onMount, tick } from "svelte";
    import semver from "semver";
    import SvgSpinnersBlocksWave from "~icons/svg-spinners/blocks-wave";
    import LucideChevronLeft from "~icons/lucide/chevron-left";
    import LucideChevronRight from "~icons/lucide/chevron-right";
    import LucideExternalLink from "~icons/lucide/external-link";
    import LucideImages from "~icons/lucide/images";
    import LucideChevronDown from "~icons/lucide/chevron-down";
    import LucideUserRound from "~icons/lucide/user-round";
    import LucideCompass from "~icons/lucide/compass";
    import LucideRefreshCw from "~icons/lucide/refresh-cw";
    import LucideX from "~icons/lucide/x";
    import { fallbackPreviewUrl } from "../lib/mods/modPreview";
    import { modalFocus } from "../lib/modalFocus";
    import {
        beginNexusSignIn,
        endorseNexusSotfMod,
        fetchNexusFileDependencies,
        fetchNexusModChangelogs,
        fetchNexusModDetails,
        fetchNexusModFiles,
        fetchNexusSotfMods,
        fetchNexusUserEndorsements,
        fetchNexusUserTrackedMods,
        finishNexusSignInWithCode,
        getNexusFileDownloadUrl,
        getNexusModDownloadUrl,
        getNexusModPageUrl,
        getNexusSession,
        NEXUS_CACHE_TTL_MINUTES,
        onNexusSignedOut,
        onNexusSignInFinished,
        onNexusSignInReceived,
        onNexusSignInStale,
        pickRecommendedNexusFile,
        reloadNexusSessionAfterSignIn,
        signOutOfNexus,
        trackNexusSotfMod,
        untrackNexusSotfMod,
        type NexusCategory,
        type NexusCategorySource,
        type NexusEndorsement,
        type NexusModChangelog,
        type NexusModDependency,
        type NexusModFile,
        type NexusMod,
        type NexusSession,
        type NexusTrackedMod,
        type NexusView
    } from "../lib/mods/nexus";
    import {
        advanceNestedDependencyTraversal,
        createNestedDependencyTraversal,
        NESTED_DEPENDENCY_BATCH_SIZE,
        NESTED_DEPENDENCY_DEPTH_STEP,
        type NestedDependencySource,
        type NestedDependencyTraversal
    } from "../lib/mods/nexusDependencyTraversal";
    import {
        nexusRichTextImageUrls,
        normalizeNexusMarkup,
        plainText,
        renderNexusRichText,
        renderOptionalNexusRichText,
        uniquePreviewUrls
    } from "../lib/mods/nexusRichText";
    import {
        extractAuthorInstructions,
        extractAuthorRequirements,
        type AuthorInstructionHint,
        type AuthorRequirementLink,
        type AuthorRequirementSource
    } from "../lib/mods/nexusAuthorHints";
    import {
        describeInstallSource,
        findMatchingInstall,
        normalizeMatchKey,
        readVortexDeployment,
        scanInstalledInventory,
        setInventoryEntryEnabled,
        type InstalledInventoryEntry
    } from "../lib/mods/modInventory";
    import { gameExePath, getDirectoryPath, isPathValid } from "../lib/store";
    import { clampNumber, cssPixels, errorMessage, formatCount } from "../lib/format";
    import type { SourceSummary } from "../lib/mods/sourceSummary";
    import * as dialog from "@tauri-apps/plugin-dialog";
    import * as shell from "@tauri-apps/plugin-shell";
    import { dirname } from "@tauri-apps/api/path";
    import { openFolder } from "../lib/utils";

    export let isActive = false;
    export let sharedSearchTerm = "";
    export let sharedSearchVersion = 0;
    export let showEmbeddedSearch = true;
    export let embeddedStorePreview = false;
    export let embeddedControlsExpanded = false;

    const dispatch = createEventDispatcher<{ searchChange: string; summaryChange: SourceSummary }>();

    type CatalogMode = "online" | "installed";
    type InstallFilter =
        | "all"
        | "attention"
        | "installed"
        | "missing"
        | "updates"
        | "disabled"
        | "vortex"
        | "native"
        | "manual"
        | "tracked"
        | "endorsements"
        | "conflicts";
    type ModTypeFilter =
        "all" | "bepinex-plugin" | "redloader-mod" | "redloader-library" | "vortex" | "native" | "manual";
    type NexusSortMode = "attention" | "updated" | "downloads" | "endorsements" | "name" | "version";
    type InstalledSortMode = "attention" | "name" | "source" | "location" | "state" | "version";
    type DependencyStatus = "installed" | "missing" | "version-mismatch" | "review";
    type InstallPlanTone = "ready" | "review" | "blocked";
    type UpdateTone = "update" | "current" | "tracked" | "review" | "neutral";
    type InstallPlacement = "auto" | "bepinex-plugin" | "redloader-mod" | "redloader-library" | "manual-review";
    type VersionComparison = "same" | "remote-newer" | "local-newer" | "different" | "unknown";
    type DetailSectionTarget = "description" | "files" | "dependencies" | "plan" | "changelog" | "deployment";
    type DetailLoadSection = "description" | "files" | "changelog";
    type NexusFileListFilter = "all" | "main" | "review" | "selected";
    type NexusSurfaceTab = "description" | "files" | "posts" | "images" | "bugs";
    type NexusSurfaceLink = {
        key: NexusSurfaceTab;
        label: string;
        status: string;
        title: string;
    };
    type DeploymentChecklistTone = "ready" | "review" | "blocked";
    type UpdateVerdict = {
        label: string;
        tone: UpdateTone;
        isUpdate: boolean;
        needsReview: boolean;
        reason: string;
    };
    type DeploymentChecklistItem = {
        key: string;
        label: string;
        value: string;
        detail: string;
        tone: DeploymentChecklistTone;
        target: DetailSectionTarget;
    };
    type NexusUiPreferences = {
        catalogMode: CatalogMode;
        nexusSearchTerm: string;
        selectedNexusCategory: string;
        selectedInstallFilter: InstallFilter;
        selectedModTypeFilter: ModTypeFilter;
        selectedNexusSort: NexusSortMode;
        selectedInstalledSort: InstalledSortMode;
    };
    type NexusLocalCatalogCache = {
        schema: number;
        updatedAt: number;
        ownerId: number;
        mods: NexusMod[];
    };
    type ResolvedDependency = NexusModDependency & {
        match: InstalledInventoryEntry | null;
        status: DependencyStatus;
        selectedCandidate?: NexusModDependency;
    };
    type ResolvedNestedDependency = Omit<NestedDependencySource, "dependency"> & {
        dependency: ResolvedDependency;
    };
    type LocalConflict = {
        key: string;
        label: string;
        entries: InstalledInventoryEntry[];
    };
    type InstallPlan = {
        action: string;
        target: string;
        placement: string;
        tone: InstallPlanTone;
        notes: string[];
    };
    type FilterCountOption<T extends string = string> = {
        count: number;
        label: string;
        value: T;
    };

    let session: NexusSession = { is_connected: false };
    let nexusSessionGeneration = 0;
    let isDisconnecting = false;
    let signInPending = false;
    let signInLink = "";
    let signInLinkCopied = false;
    let signInCode = "";
    let signInCodeBusy = false;
    // The attempt the page is waiting for, and whether the Manager already has its code.
    let signInAttempt = 0;
    let signInFinishing = false;
    let stopSignInListener: (() => void) | null = null;
    let stopSignedOutListener: (() => void) | null = null;
    let stopSignInStaleListener: (() => void) | null = null;
    let stopSignInReceivedListener: (() => void) | null = null;
    let mods: NexusMod[] = [];
    let knownNexusDetails: Record<number, NexusMod> = {};
    let knownNexusPreviewUrls: Record<number, string[]> = {};
    let catalogPreviewCacheVersion = 0;
    let catalogPreviewIndexes: Record<number, number> = {};
    let activeCatalogPreviewLoadId: number | null = null;
    let catalogPreviewLoadNotices: Record<number, string> = {};
    let selectedDetailPreviewIndex = 0;
    let detailDescriptionExpanded = false;
    let currentDetailPreviewUrls: string[] = [];
    let currentDetailPreviewIndex = 0;
    let selectedDetailDescription = "";
    let selectedDetailDescriptionHtml = "";
    let selectedDetailDescriptionCanToggle = false;
    let selectedFileDescriptionHtml = "";
    let selectedFileChangelogHtml = "";
    let selectedFileNotesAvailable = false;
    let nexusCategories: NexusCategory[] = [];
    let endorsements: NexusEndorsement[] = [];
    let endorsementsLoaded = false;
    let trackedMods: NexusTrackedMod[] = [];
    let trackedModsLoaded = false;
    let inventory: InstalledInventoryEntry[] = [];
    let inventoryRequestId = 0;
    let isDestroyed = false;
    let isMounted = false;
    let nexusInitialized = false;
    let catalogScroller: HTMLDivElement | null = null;
    let selectedView: NexusView = "all";
    let catalogMode: CatalogMode = "online";
    let nexusSearchTerm = "";
    let lastAppliedSharedSearchVersion = 0;
    let selectedNexusCategory = "all";
    let selectedInstallFilter: InstallFilter = "all";
    let selectedModTypeFilter: ModTypeFilter = "all";
    let selectedNexusSort: NexusSortMode = "attention";
    let selectedInstalledSort: InstalledSortMode = "attention";
    let nexusCatalogLoadedAt: number | null = null;
    let nexusLocalCatalogLoadedAt: number | null = null;
    let nexusLocalCatalogCount = 0;
    let nexusLatestApiRowCount = 0;
    let nexusCatalogUsedLocalFallback = false;
    let nexusCategoryOptions: string[] = [];
    let nexusCategoryFilterOptions: FilterCountOption[] = [];
    let installFilterOptions: FilterCountOption<InstallFilter>[] = [];
    let modTypeFilterOptions: FilterCountOption<ModTypeFilter>[] = [];
    let visibleNexusMods: NexusMod[] = [];
    let visibleInstalledEntries: InstalledInventoryEntry[] = [];
    let nexusEmptyTitle = "";
    let nexusEmptyDetail = "";
    let nexusEmptyChips: string[] = [];
    let updateCount = 0;
    let onlineAttentionCount = 0;
    let installedAttentionCount = 0;
    let endorsementQueueCount = 0;
    let trackedMissingCount = 0;
    let showFullActionQueue = true;
    let resolvedDependencies: ResolvedDependency[] = [];
    let detailDependenciesFirst = false;
    let hasActiveNexusFilters = false;
    let isLoading = false;
    let catalogRequestId = 0;
    let isCatalogLoading = false;
    let catalogLoadingMessage = "";
    let catalogError = "";
    let detailLoadingSections: DetailLoadSection[] = [];
    let detailErrors: Record<DetailLoadSection, string> = { description: "", files: "", changelog: "" };
    let status = "";
    let vortexStagingPath: string | null = null;
    let selectedMod: NexusMod | null = null;
    let detailGeneration = 0;
    let dependencyRequestId = 0;
    let selectedModDetails: NexusMod | null = null;
    let selectedModFiles: NexusModFile[] = [];
    let selectedFileId: number | null = null;
    let selectedFileListFilter: NexusFileListFilter = "all";
    let recommendedNexusFile: NexusModFile | null = null;
    let selectedFileCanUseRecommended = false;
    let selectedFileRecommendedActionTitle = "";
    let selectedFileFooterReviewVisible = false;
    let selectedFileFooterReviewTitle = "";
    let selectedDependencies: NexusModDependency[] = [];
    let selectedDependencyMessage = "";
    let selectedAuthorRequirements: AuthorRequirementLink[] = [];
    let selectedAuthorInstructions: AuthorInstructionHint[] = [];
    let nexusSurfaceLinks: NexusSurfaceLink[] = [];
    let authorRequirementReviewCount = 0;
    let authorRequirementDetectedCount = 0;
    let authorRequirementWarningCount = 0;
    let nestedDependencySources: NestedDependencySource[] = [];
    let nestedDependencyTraversal: NestedDependencyTraversal | null = null;
    let resolvedNestedDependencies: ResolvedNestedDependency[] = [];
    let isResolvingNestedDependencies = false;
    let nestedDependencySummary = "";
    let nestedDependencyRequestId = 0;
    let dependencySummaryText = "";
    let apiDependencyReadinessText = "";
    let authorRequirementReadinessText = "";
    let nestedDependencyReadinessText = "";
    let showDependencyFooterReview = false;
    let dependencyFooterReviewText = "";
    let dependencyFooterReviewTooltip = "";
    let selectedChangelogs: NexusModChangelog[] = [];
    let detailBackStack: NexusMod[] = [];
    let selectedInstallMatch: InstalledInventoryEntry | null = null;
    let selectedInstallConflict: LocalConflict | null = null;
    let selectedInstallPlan: InstallPlan = {
        action: "Choose a file",
        target: "-",
        placement: "Auto",
        tone: "blocked",
        notes: ["Select a Nexus file before handing it to Vortex."]
    };
    let deploymentChecklistItems: DeploymentChecklistItem[] = [];
    let selectedInstallPlacement: InstallPlacement = "auto";
    let selectedInstallActionButtonLabel = "Choose File";
    let activeNexusActionId: number | null = null;
    let activeNexusEndorseId: number | null = null;
    let activeNexusTrackId: number | null = null;
    let activeConflictEntryKey: string | null = null;
    let isRefreshingInventory = false;
    let refreshCooldownSeconds = 0;
    let refreshCooldownTimer: number | null = null;
    let nexusUiPreferencesLoaded = false;
    let nexusPageElement: HTMLDivElement | null = null;
    let nexusLayoutObserver: ResizeObserver | null = null;
    let nexusLayoutFrame: number | null = null;
    let nexusWindowResizeHandler: (() => void) | null = null;
    let nexusCatalogTight = false;
    let nexusCatalogVeryTight = false;
    let detailDescriptionSectionElement: HTMLDivElement | null = null;
    let detailFilesSectionElement: HTMLDivElement | null = null;
    let detailDependenciesSectionElement: HTMLDivElement | null = null;
    let detailInstallPlanSectionElement: HTMLDivElement | null = null;
    let detailChangelogSectionElement: HTMLDivElement | null = null;
    let detailFooterElement: HTMLDivElement | null = null;

    const NEXUS_UI_PREFERENCES_KEY = "openacai-nexus-ui-preferences";
    const NEXUS_LOCAL_CATALOG_KEY = "openacai-nexus-sotf-catalog-v1";
    const NEXUS_LOCAL_CATALOG_SCHEMA = 2;
    const NEXUS_LOCAL_CATALOG_MAX_MODS = 5000;
    const NEXUS_LOCAL_CATALOG_MAX_AGE_MS = 24 * 60 * 60 * 1000;
    const NEXUS_MANUAL_REFRESH_COOLDOWN_MS = 60_000;
    const NEXUS_PLACEHOLDER_IMAGE = fallbackPreviewUrl;
    const NEXUS_DETAIL_PLACEHOLDER_IMAGE = fallbackPreviewUrl;
    const NEXUS_DESCRIPTION_FALLBACK =
        "No directions or description are available through the Nexus API for this mod. Open the Nexus page to review author instructions before installing.";
    const CATALOG_MODES: CatalogMode[] = ["online", "installed"];
    const INSTALL_FILTERS: InstallFilter[] = [
        "all",
        "attention",
        "installed",
        "missing",
        "updates",
        "disabled",
        "vortex",
        "native",
        "manual",
        "tracked",
        "endorsements",
        "conflicts"
    ];
    const MOD_TYPE_FILTERS: ModTypeFilter[] = [
        "all",
        "bepinex-plugin",
        "redloader-mod",
        "redloader-library",
        "vortex",
        "native",
        "manual"
    ];
    const INSTALL_PLACEMENTS: InstallPlacement[] = [
        "auto",
        "bepinex-plugin",
        "redloader-mod",
        "redloader-library",
        "manual-review"
    ];
    const NEXUS_SORT_MODES: NexusSortMode[] = ["attention", "updated", "downloads", "endorsements", "name", "version"];
    const INSTALLED_SORT_MODES: InstalledSortMode[] = ["attention", "name", "source", "location", "state", "version"];
    let nextManualRefreshAt = 0;
    $: isDetailLoading = detailLoadingSections.length > 0;
    $: manualRefreshButtonLabel = refreshCooldownSeconds > 0 ? `Refresh ${refreshCooldownSeconds}s` : "Refresh";
    $: manualRefreshButtonTitle =
        refreshCooldownSeconds > 0
            ? `Manual Nexus refresh available in ${refreshCooldownSeconds}s`
            : "Refresh Nexus data";

    $: nexusCategoryOptions = buildNexusCategoryOptions(nexusCategories, mods);
    $: if (
        selectedNexusCategory !== "all" &&
        nexusCategoryOptions.length > 0 &&
        !nexusCategoryOptions.includes(selectedNexusCategory)
    ) {
        selectedNexusCategory = "all";
    }
    $: installedCount = inventory.length;
    $: vortexCount = inventory.filter(entry => entry.installSource === "vortex").length;
    $: nativeCount = inventory.filter(entry => entry.installSource === "native").length;
    $: manualCount = inventory.filter(entry => entry.installSource === "manual").length;
    $: disabledCount = inventory.filter(entry => !entry.enabled).length;
    $: trackedCount = trackedMods.length;
    $: selectedNexusFile = selectedModFiles.find(file => file.file_id === selectedFileId) ?? null;
    $: recommendedNexusFileId = pickRecommendedNexusFile(selectedModFiles)?.file_id ?? null;
    $: recommendedNexusFile = selectedModFiles.find(file => file.file_id === recommendedNexusFileId) ?? null;
    $: selectedFileCanUseRecommended = Boolean(
        selectedNexusFile && recommendedNexusFile && selectedNexusFile.file_id !== recommendedNexusFile.file_id
    );
    $: selectedFileRecommendedActionTitle = recommendedNexusFile
        ? `Switch back to the recommended Nexus file: ${recommendedNexusFile.name}.`
        : "Nexus did not return a recommended file for this mod.";
    $: selectedFileFooterReviewVisible = Boolean(selectedNexusFile && isReviewNexusFile(selectedNexusFile));
    $: selectedFileFooterReviewTitle = selectedNexusFile
        ? `The selected file is marked ${fileChoiceCategoryLabel(selectedNexusFile)}. Jump to Files to review the safer recommended choice before Vortex handoff.`
        : "Jump to file choices before Vortex handoff.";
    $: displayedSelectedModFiles = filterDisplayedNexusFiles(
        selectedModFiles,
        recommendedNexusFileId,
        selectedFileId,
        selectedFileListFilter
    );
    $: {
        selectedMod;
        selectedModDetails;
        selectedNexusFile;
        selectedChangelogs;
        currentDetailPreviewUrls = selectedDetailPreviewUrls();
        if (selectedMod) {
            rememberNexusPreviewUrls(selectedMod.mod_id, currentDetailPreviewUrls);
        }
    }
    $: {
        selectedDetailPreviewIndex;
        currentDetailPreviewUrls;
        currentDetailPreviewIndex = selectedDetailPreviewIndexValue(currentDetailPreviewUrls);
    }
    $: {
        selectedMod;
        selectedModDetails;
        selectedNexusFile;
        selectedChangelogs;
        detailErrors.description;
        detailLoadingSections;
        selectedDetailDescription = selectedDetailDescriptionText();
        selectedDetailDescriptionHtml = selectedDetailDescriptionMarkup();
        selectedDetailDescriptionCanToggle = shouldOfferDetailDescriptionToggle(
            selectedDetailDescription,
            selectedDetailDescriptionSource()
        );
        const authorSources = selectedAuthorRequirementSources();
        selectedAuthorRequirements = extractAuthorRequirements(
            authorSources,
            selectedModDetails?.mod_id ?? selectedMod?.mod_id,
            inventory
        );
        selectedAuthorInstructions = extractAuthorInstructions(authorSources);
        nexusSurfaceLinks = buildNexusSurfaceLinks(
            selectedDetailDescription,
            selectedModFiles.length,
            currentDetailPreviewUrls.length
        );
        if (!selectedDetailDescriptionCanToggle && detailDescriptionExpanded) {
            detailDescriptionExpanded = false;
        }
    }
    $: localConflicts = findLocalConflicts(inventory);
    $: localConflictEntryKeys = new Set(localConflicts.flatMap(conflict => conflict.entries.map(inventoryEntryKey)));
    $: conflictCount = localConflictEntryKeys.size;
    $: {
        mods;
        knownNexusDetails;
        updateCount = inventory.filter(hasInventoryUpdate).length;
    }
    $: {
        inventory;
        trackedMods;
        localConflictEntryKeys;
        onlineAttentionCount = mods.filter(nexusNeedsAttention).length;
    }
    $: {
        mods;
        knownNexusDetails;
        localConflictEntryKeys;
        installedAttentionCount = inventory.filter(inventoryNeedsAttention).length;
    }
    $: {
        inventory;
        endorsements;
        endorsementsLoaded;
        endorsementQueueCount = inventory.filter(inventoryEntryNeedsEndorsement).length;
    }
    $: {
        inventory;
        trackedMods;
        trackedMissingCount = trackedMods.filter(tracked => !inventoryHasNexusModId(tracked.mod_id)).length;
    }
    $: showFullActionQueue =
        !endorsementsLoaded ||
        !trackedModsLoaded ||
        endorsementQueueCount > 0 ||
        trackedMissingCount > 0 ||
        updateCount > 0 ||
        disabledCount > 0 ||
        conflictCount > 0 ||
        isActionQueueFilter(selectedInstallFilter);
    $: {
        nexusSearchTerm;
        selectedNexusCategory;
        selectedInstallFilter;
        selectedModTypeFilter;
        selectedNexusSort;
        inventory;
        trackedMods;
        localConflictEntryKeys;
        visibleNexusMods = sortNexusMods(mods.filter(matchesNexusFilters));
    }
    $: {
        nexusSearchTerm;
        selectedInstallFilter;
        selectedModTypeFilter;
        selectedInstalledSort;
        trackedMods;
        knownNexusDetails;
        localConflictEntryKeys;
        visibleInstalledEntries = sortInstalledEntries(inventory.filter(matchesInstalledFilters));
    }
    $: hasActiveNexusFilters =
        nexusSearchTerm.trim().length > 0 ||
        (catalogMode === "online" && selectedNexusCategory !== "all") ||
        selectedInstallFilter !== "all" ||
        selectedModTypeFilter !== "all";
    $: dispatch("summaryChange", {
        visible: catalogMode === "online" ? visibleNexusMods.length : visibleInstalledEntries.length,
        total: catalogMode === "online" ? mods.length : installedCount,
        mode: catalogMode === "online" ? viewLabel(selectedView) : "Installed",
        note:
            catalogMode === "online" && catalogError
                ? mods.length > 0
                    ? "Showing retained results"
                    : "Catalog unavailable"
                : catalogMode === "online" && isCatalogLoading
                  ? "Loading catalog"
                  : nexusSummaryNote(),
        activeFilters:
            (catalogMode === "online" && selectedNexusCategory !== "all") ||
            selectedInstallFilter !== "all" ||
            selectedModTypeFilter !== "all",
        attention: catalogMode === "online" ? onlineAttentionCount : installedAttentionCount
    });
    $: {
        catalogMode;
        mods;
        inventory;
        nexusSearchTerm;
        selectedNexusCategory;
        selectedInstallFilter;
        selectedModTypeFilter;
        nexusCategoryOptions;
        trackedMods;
        localConflictEntryKeys;
        knownNexusDetails;
        endorsements;
        endorsementsLoaded;
        nexusCategoryFilterOptions = buildNexusCategoryFilterOptions();
        installFilterOptions = buildInstallFilterOptions();
        modTypeFilterOptions = buildModTypeFilterOptions();
    }
    $: {
        catalogMode;
        selectedView;
        nexusSearchTerm;
        selectedNexusCategory;
        selectedInstallFilter;
        selectedModTypeFilter;
        selectedNexusSort;
        selectedInstalledSort;
        mods.length;
        inventory.length;
        visibleNexusMods.length;
        visibleInstalledEntries.length;
        hasActiveNexusFilters;
        catalogError;
        const emptyState = buildNexusEmptyState();
        nexusEmptyTitle = emptyState.title;
        nexusEmptyDetail = emptyState.detail;
        nexusEmptyChips = emptyState.chips;
    }
    $: if (sharedSearchVersion > 0 && sharedSearchVersion !== lastAppliedSharedSearchVersion) {
        lastAppliedSharedSearchVersion = sharedSearchVersion;
        applySharedSearch(sharedSearchTerm);
    }
    $: {
        inventory;
        resolvedDependencies = selectedDependencies.map(resolveDependencyStatus);
    }
    $: nestedDependencySources = nestedDependencyTraversal?.sources ?? [];
    $: selectedDependencyLookupState = installPlanDependencyLookupState(selectedDependencyMessage);
    $: apiDependencyNeedsReview =
        selectedDependencyLookupState === "checking" || selectedDependencyLookupState === "failed";
    $: nestedDependencyCheckPending =
        isResolvingNestedDependencies ||
        (resolvedDependencies.some(canCheckNestedDependency) && nestedDependencyTraversal?.status !== "complete");
    $: nestedDependencySummary = isResolvingNestedDependencies
        ? `Checking up to ${NESTED_DEPENDENCY_BATCH_SIZE} remaining dependency files...`
        : describeNestedDependencyTraversal(nestedDependencyTraversal);
    $: nestedDependencyProgressLabel = isResolvingNestedDependencies
        ? "Checking nested files"
        : nestedDependencyTraversal?.status === "failed"
          ? "Check stopped"
          : nestedDependencyTraversal?.status === "partial"
            ? `${nestedDependencyTraversal.pending.length} file${nestedDependencyTraversal.pending.length === 1 ? "" : "s"} remaining`
            : nestedDependencyTraversal?.status === "complete"
              ? "Check complete"
              : nestedDependencyCheckPending
                ? "Not checked"
                : "No nested file IDs";
    $: {
        inventory;
        nestedDependencySources;
        resolvedNestedDependencies = nestedDependencySources.map(source => ({
            ...source,
            dependency: resolveDependencyStatus(source.dependency)
        }));
    }
    $: dependencyIssueCount = resolvedDependencies.filter(
        dependency => dependency.status === "missing" || dependency.status === "version-mismatch"
    ).length;
    $: dependencyReviewCount = resolvedDependencies.filter(dependency => dependency.status === "review").length;
    $: dependencyInstalledCount = resolvedDependencies.filter(dependency => dependency.status === "installed").length;
    $: dependencyMissingCount = resolvedDependencies.filter(dependency => dependency.status === "missing").length;
    $: dependencyMismatchCount = resolvedDependencies.filter(
        dependency => dependency.status === "version-mismatch"
    ).length;
    $: nestedDependencyIssueCount = resolvedNestedDependencies.filter(
        source => source.dependency.status === "missing" || source.dependency.status === "version-mismatch"
    ).length;
    $: nestedDependencyReviewCount = resolvedNestedDependencies.filter(
        source => source.dependency.status === "review"
    ).length;
    $: nestedDependencyInstalledCount = resolvedNestedDependencies.filter(
        source => source.dependency.status === "installed"
    ).length;
    $: nestedDependencyMissingCount = resolvedNestedDependencies.filter(
        source => source.dependency.status === "missing"
    ).length;
    $: nestedDependencyMismatchCount = resolvedNestedDependencies.filter(
        source => source.dependency.status === "version-mismatch"
    ).length;
    $: authorRequirementReviewCount = selectedAuthorRequirements.filter(
        requirement => requirement.status === "review"
    ).length;
    $: authorRequirementDetectedCount = selectedAuthorRequirements.filter(
        requirement => requirement.status === "detected"
    ).length;
    $: authorRequirementWarningCount = selectedAuthorRequirements.filter(
        requirement => requirement.status === "warning"
    ).length;
    $: totalDependencyIssueCount = dependencyIssueCount + nestedDependencyIssueCount;
    $: totalDependencyReviewCount =
        dependencyReviewCount +
        nestedDependencyReviewCount +
        authorRequirementReviewCount +
        authorRequirementWarningCount;
    $: {
        selectedDependencyMessage;
        resolvedDependencies;
        resolvedNestedDependencies;
        selectedAuthorRequirements;
        totalDependencyIssueCount;
        totalDependencyReviewCount;
        dependencyInstalledCount;
        dependencyMissingCount;
        dependencyMismatchCount;
        dependencyReviewCount;
        nestedDependencyInstalledCount;
        nestedDependencyMissingCount;
        nestedDependencyMismatchCount;
        nestedDependencyReviewCount;
        authorRequirementDetectedCount;
        authorRequirementReviewCount;
        authorRequirementWarningCount;
        nestedDependencyCheckPending;
        nestedDependencyProgressLabel;
        selectedDependencyLookupState;
        dependencySummaryText = dependencySummaryLabel();
        apiDependencyReadinessText = apiDependencyReadinessLabel();
        authorRequirementReadinessText = authorRequirementReadinessLabel();
        nestedDependencyReadinessText = nestedDependencyReadinessLabel();
        showDependencyFooterReview = shouldShowDependencyFooterReviewAction();
        dependencyFooterReviewText = dependencyFooterReviewLabel();
        dependencyFooterReviewTooltip = dependencyFooterReviewTitle();
    }
    $: detailDependenciesFirst =
        totalDependencyIssueCount > 0 ||
        totalDependencyReviewCount > 0 ||
        resolvedDependencies.length > 0 ||
        resolvedNestedDependencies.length > 0 ||
        selectedAuthorRequirements.length > 0 ||
        isResolvingNestedDependencies;
    $: detailDependencyNavText = describeDetailDependencyNav(
        totalDependencyIssueCount,
        totalDependencyReviewCount,
        resolvedDependencies.length,
        resolvedNestedDependencies.length,
        selectedAuthorRequirements.length,
        authorRequirementWarningCount,
        selectedDependencyLookupState === "failed"
            ? "Lookup failed"
            : selectedDependencyLookupState === "checking"
              ? "Checking API rows"
              : nestedDependencyCheckPending
                ? nestedDependencyProgressLabel
                : ""
    );
    $: selectedInstallMatch = selectedMod ? findMatchingInstall(inventory, selectedMod.name, selectedMod.mod_id) : null;
    $: {
        localConflicts;
        selectedInstallConflict = conflictForEntry(selectedInstallMatch);
    }
    $: selectedInstallPlan = buildInstallPlan(
        selectedModDetails ?? selectedMod,
        selectedNexusFile,
        selectedInstallMatch,
        selectedInstallConflict,
        resolvedDependencies,
        resolvedNestedDependencies,
        selectedAuthorRequirements,
        selectedDependencyMessage,
        nestedDependencyCheckPending,
        nestedDependencySummary,
        isResolvingNestedDependencies,
        vortexStagingPath,
        selectedInstallPlacement
    );
    $: selectedInstallActionButtonLabel =
        selectedInstallPlan.tone === "blocked"
            ? "Choose File"
            : selectedInstallPlan.tone === "review"
              ? `${selectedInstallPlan.action} Anyway`
              : selectedInstallPlan.action;
    $: selectedInstallFileLabel = selectedNexusFile
        ? `${fileChoiceCategoryLabel(selectedNexusFile)} - ${selectedNexusFile.name}`
        : "No file selected";
    $: selectedFileVersionLabel = selectedNexusFile ? fileVersionLabel(selectedNexusFile) : "-";
    $: selectedFileUploadedLabel = selectedNexusFile
        ? formatTimestamp(selectedNexusFile.uploaded_timestamp, selectedNexusFile.uploaded_time)
        : "-";
    $: selectedFileSizeLabel = selectedNexusFile ? formatSizeKb(selectedNexusFile.size) : "-";
    $: selectedFileReviewCount = selectedModFiles.filter(isReviewNexusFile).length;
    $: selectedFileRecommendedCount = selectedModFiles.filter(file =>
        isMainNexusFileChoice(file, recommendedNexusFileId)
    ).length;
    $: fileChoiceReadinessText = detailErrors.files
        ? "Files unavailable"
        : describeFileChoiceReadiness(
              selectedModFiles.length,
              selectedFileRecommendedCount,
              selectedFileReviewCount,
              detailLoadingSections.includes("files")
          );
    $: selectedFileReadinessText = describeSelectedFileReadiness(
        selectedNexusFile,
        recommendedNexusFileId,
        selectedModFiles.length
    );
    $: fileReviewReadinessText = detailErrors.files
        ? "Files need a retry"
        : detailLoadingSections.includes("files")
          ? "Loading files"
          : describeFileReviewReadiness(selectedModFiles.length, selectedFileReviewCount);
    $: {
        selectedNexusFile;
        recommendedNexusFileId;
        selectedInstallFileLabel;
        selectedFileReadinessText;
        selectedInstallPlan;
        selectedInstallPlacement;
        selectedDependencyMessage;
        totalDependencyIssueCount;
        totalDependencyReviewCount;
        resolvedDependencies;
        selectedAuthorRequirements;
        resolvedNestedDependencies;
        nestedDependencySources;
        nestedDependencySummary;
        nestedDependencyCheckPending;
        nestedDependencyProgressLabel;
        apiDependencyReadinessText;
        authorRequirementReadinessText;
        nestedDependencyReadinessText;
        isResolvingNestedDependencies;
        vortexStagingPath;
        selectedInstallConflict;
        selectedInstallMatch;
        deploymentChecklistItems = buildDeploymentChecklistItems();
    }
    $: {
        selectedNexusFile;
        selectedFileDescriptionHtml = renderOptionalNexusRichText(selectedNexusFile?.description);
        selectedFileChangelogHtml = renderOptionalNexusRichText(selectedNexusFile?.changelog_html);
        selectedFileNotesAvailable = Boolean(selectedFileDescriptionHtml || selectedFileChangelogHtml);
    }
    $: {
        catalogMode;
        nexusSearchTerm;
        selectedNexusCategory;
        selectedInstallFilter;
        selectedModTypeFilter;
        selectedNexusSort;
        selectedInstalledSort;
        if (nexusUiPreferencesLoaded) {
            persistNexusUiPreferences();
        }
    }
    $: {
        session.is_connected;
        session.rate_limit;
        status;
        catalogError;
        isCatalogLoading;
        catalogMode;
        selectedInstallFilter;
        visibleNexusMods.length;
        visibleInstalledEntries.length;
        localConflicts.length;
        selectedMod;
        selectedModFiles.length;
        selectedDependencies.length;
        resolvedNestedDependencies.length;
        void measureNexusLayoutAfterTick();
    }

    $: {
        catalogMode;
        selectedView;
        nexusSearchTerm;
        selectedNexusCategory;
        selectedInstallFilter;
        selectedModTypeFilter;
        selectedNexusSort;
        selectedInstalledSort;
        void resetCatalogScroll();
    }

    async function resetCatalogScroll() {
        await tick();
        if (catalogScroller) catalogScroller.scrollTop = 0;
    }

    $: if (isMounted && isActive && !nexusInitialized) {
        void initializeNexusAccount();
    }

    onMount(async () => {
        setupNexusLayoutObserver();
        loadNexusUiPreferences();
        if (sharedSearchVersion > 0) {
            applySharedSearch(sharedSearchTerm);
            lastAppliedSharedSearchVersion = sharedSearchVersion;
        }
        isMounted = true;
        const stopSignIn = await onNexusSignInFinished((error, attempt) => void finishNexusSignIn(error, attempt));
        const stopSignInReceived = await onNexusSignInReceived(noteSignInReceived);
        const stopSignedOut = await onNexusSignedOut(handleNexusSignedOut);
        const stopSignInStale = await onNexusSignInStale(noteStaleSignIn);
        if (isDestroyed) {
            stopSignIn();
            stopSignedOut();
            stopSignInStale();
            stopSignInReceived();
        } else {
            stopSignInListener = stopSignIn;
            stopSignedOutListener = stopSignedOut;
            stopSignInStaleListener = stopSignInStale;
            stopSignInReceivedListener = stopSignInReceived;
        }
        await refreshInventory();
        if (isDestroyed) return;

        await measureNexusLayoutAfterTick();
    });

    onDestroy(() => {
        isDestroyed = true;
        nexusSessionGeneration += 1;
        catalogRequestId += 1;
        inventoryRequestId += 1;
        detailGeneration += 1;
        clearNestedDependencyCheck();
        stopSignInListener?.();
        stopSignedOutListener?.();
        stopSignInStaleListener?.();
        stopSignInReceivedListener?.();
        cleanupManualRefreshCooldown();
        cleanupNexusLayoutObserver();
    });

    function setupNexusLayoutObserver() {
        nexusWindowResizeHandler = () => scheduleNexusLayoutMeasure();
        window.addEventListener("resize", nexusWindowResizeHandler);

        if ("ResizeObserver" in window) {
            nexusLayoutObserver = new ResizeObserver(() => scheduleNexusLayoutMeasure());
            if (nexusPageElement) {
                nexusLayoutObserver.observe(nexusPageElement);
            }
        }

        scheduleNexusLayoutMeasure();
    }

    function cleanupNexusLayoutObserver() {
        if (nexusWindowResizeHandler) {
            window.removeEventListener("resize", nexusWindowResizeHandler);
            nexusWindowResizeHandler = null;
        }

        nexusLayoutObserver?.disconnect();
        nexusLayoutObserver = null;

        if (nexusLayoutFrame !== null) {
            window.cancelAnimationFrame(nexusLayoutFrame);
            nexusLayoutFrame = null;
        }
    }

    async function measureNexusLayoutAfterTick() {
        await tick();
        if (nexusLayoutObserver && nexusPageElement) {
            nexusLayoutObserver.disconnect();
            nexusLayoutObserver.observe(nexusPageElement);
        }
        scheduleNexusLayoutMeasure();
    }

    function scheduleNexusLayoutMeasure() {
        if (nexusLayoutFrame !== null) {
            return;
        }

        nexusLayoutFrame = window.requestAnimationFrame(() => {
            nexusLayoutFrame = null;
            measureNexusLayout();
        });
    }

    function measureNexusLayout() {
        const page = nexusPageElement;
        if (!page) {
            return;
        }

        const catalogPanel = page.querySelector<HTMLElement>(".catalog-panel");
        const scroller = page.querySelector<HTMLElement>(".nexus-scroller");
        if (!catalogPanel || !scroller) {
            return;
        }

        const pageRect = page.getBoundingClientRect();
        const catalogRect = catalogPanel.getBoundingClientRect();
        const pageStyle = getComputedStyle(page);
        const bottomGuard =
            cssPixels(pageStyle.getPropertyValue("--nexus-scroll-bottom-guard")) ||
            cssPixels(getComputedStyle(document.documentElement).getPropertyValue("--app-bottom-safe-area")) ||
            42;
        const catalogStyle = getComputedStyle(catalogPanel);
        const catalogGap = cssPixels(catalogStyle.rowGap || catalogStyle.gap);
        const catalogChrome = Array.from(catalogPanel.children).filter(
            (child): child is HTMLElement =>
                child instanceof HTMLElement && child !== scroller && getComputedStyle(child).display !== "none"
        );

        const chromeHeight =
            catalogChrome.reduce((sum, child) => sum + child.getBoundingClientRect().height, 0) +
            Math.max(0, catalogChrome.length) * catalogGap;
        const availableCatalogHeight = clampNumber(
            pageRect.bottom - catalogRect.top - bottomGuard,
            320,
            Math.max(320, pageRect.height - bottomGuard)
        );
        const targetScrollerHeight = clampNumber(availableCatalogHeight - chromeHeight, 260, availableCatalogHeight);
        const shouldTightenCatalog = pageRect.height < 920 || targetScrollerHeight < 430;
        const shouldVeryTightenCatalog = pageRect.height < 760 || targetScrollerHeight < 340;
        const desiredVisibleRows = targetScrollerHeight >= 620 ? 3.9 : shouldTightenCatalog ? 2.7 : 3.2;
        const cardMin = shouldTightenCatalog ? 112 : 126;
        const cardMax = shouldTightenCatalog ? 156 : 190;
        const thumbWidthRatio = shouldTightenCatalog ? 0.11 : 0.16;
        const targetCardHeight = clampNumber(targetScrollerHeight / desiredVisibleRows, cardMin, cardMax);
        const targetThumbWidth = clampNumber(
            pageRect.width * thumbWidthRatio,
            shouldTightenCatalog ? 96 : 126,
            shouldTightenCatalog ? 164 : 230
        );

        page.style.setProperty("--nexus-catalog-target-height", `${Math.round(availableCatalogHeight)}px`);
        page.style.setProperty("--nexus-scroller-target-height", `${Math.round(targetScrollerHeight)}px`);
        page.style.setProperty("--nexus-card-min-height", `${Math.round(targetCardHeight)}px`);
        page.style.setProperty("--nexus-thumb-width", `${Math.round(targetThumbWidth)}px`);
        nexusCatalogTight = shouldTightenCatalog;
        nexusCatalogVeryTight = shouldVeryTightenCatalog;
    }

    async function initializeNexusAccount() {
        nexusInitialized = true;
        isLoading = true;
        const generation = nexusSessionGeneration;
        try {
            await refreshSession();
            if (!isCurrentNexusSession(generation) || !isActive) return;
            await loadMods();
        } finally {
            if (!isDestroyed && generation === nexusSessionGeneration) {
                isLoading = false;
                if (!isActive && nexusCatalogLoadedAt === null) nexusInitialized = false;
            }
        }
    }

    async function refreshSession() {
        const generation = nexusSessionGeneration;
        try {
            const nextSession = await getNexusSession();
            if (isDestroyed || generation !== nexusSessionGeneration) return;
            if (nextSession.is_connected && !nexusAccountId(nextSession))
                throw new Error("Nexus did not return a valid account identity. Reconnect to continue.");
            if (nexusAccountId(session) !== nexusAccountId(nextSession) && session.is_connected)
                clearNexusAccountState();
            session = nextSession;
            if (!nexusAccountId()) clearNexusAccountState();
            else readNexusLocalCatalog();
        } catch (error) {
            if (isDestroyed || generation !== nexusSessionGeneration) return;
            const message = `${error}`;
            clearNexusAccountState();
            session = {
                is_connected: false,
                error: isTauriBridgeError(message) ? undefined : message
            };
        }
    }

    function isTauriBridgeError(message: string): boolean {
        return message.includes("__TAURI_IPC__") || message.includes("reading 'invoke'");
    }

    function isCurrentNexusSession(generation: number): boolean {
        return !isDestroyed && !isDisconnecting && nexusAccountId() !== null && generation === nexusSessionGeneration;
    }

    function nexusRequestError(error: unknown): string {
        const message = errorMessage(error).replace(/\s+/g, " ").trim();
        return message.length > 280
            ? `${message.slice(0, 277)}...`
            : message || "The request could not be completed. Try again.";
    }

    function loadNexusUiPreferences() {
        try {
            const parsed = JSON.parse(
                localStorage.getItem(NEXUS_UI_PREFERENCES_KEY) ?? "null"
            ) as Partial<NexusUiPreferences> | null;
            if (parsed && typeof parsed === "object") {
                catalogMode = validOption(parsed.catalogMode, CATALOG_MODES, catalogMode);
                nexusSearchTerm = typeof parsed.nexusSearchTerm === "string" ? parsed.nexusSearchTerm : "";
                selectedNexusCategory =
                    typeof parsed.selectedNexusCategory === "string" ? parsed.selectedNexusCategory : "all";
                selectedInstallFilter = validOption(
                    parsed.selectedInstallFilter,
                    INSTALL_FILTERS,
                    selectedInstallFilter
                );
                selectedModTypeFilter = validOption(
                    parsed.selectedModTypeFilter,
                    MOD_TYPE_FILTERS,
                    selectedModTypeFilter
                );
                selectedNexusSort = validOption(parsed.selectedNexusSort, NEXUS_SORT_MODES, selectedNexusSort);
                selectedInstalledSort = validOption(
                    parsed.selectedInstalledSort,
                    INSTALLED_SORT_MODES,
                    selectedInstalledSort
                );
            }
        } catch {
            localStorage.removeItem(NEXUS_UI_PREFERENCES_KEY);
        } finally {
            nexusUiPreferencesLoaded = true;
        }
    }

    function persistNexusUiPreferences() {
        const preferences: NexusUiPreferences = {
            catalogMode,
            nexusSearchTerm,
            selectedNexusCategory,
            selectedInstallFilter,
            selectedModTypeFilter,
            selectedNexusSort,
            selectedInstalledSort
        };
        localStorage.setItem(NEXUS_UI_PREFERENCES_KEY, JSON.stringify(preferences));
    }

    function validOption<T extends string>(value: unknown, options: T[], fallback: T): T {
        return typeof value === "string" && options.includes(value as T) ? (value as T) : fallback;
    }

    function nexusAccountId(account = session): number | null {
        const id = account.is_connected ? account.user?.user_id : undefined;
        return typeof id === "number" && Number.isSafeInteger(id) && id > 0 ? id : null;
    }

    function discardNexusLocalCatalog() {
        localStorage.removeItem(NEXUS_LOCAL_CATALOG_KEY);
        nexusLocalCatalogLoadedAt = null;
        nexusLocalCatalogCount = 0;
    }

    function readNexusLocalCatalog(): NexusLocalCatalogCache | null {
        try {
            const parsed = JSON.parse(
                localStorage.getItem(NEXUS_LOCAL_CATALOG_KEY) ?? "null"
            ) as Partial<NexusLocalCatalogCache> | null;
            const ownerId = nexusAccountId();
            const now = Date.now();
            if (
                !ownerId ||
                !parsed ||
                parsed.schema !== NEXUS_LOCAL_CATALOG_SCHEMA ||
                parsed.ownerId !== ownerId ||
                typeof parsed.updatedAt !== "number" ||
                !Number.isFinite(parsed.updatedAt) ||
                parsed.updatedAt > now ||
                now - parsed.updatedAt >= NEXUS_LOCAL_CATALOG_MAX_AGE_MS ||
                !Array.isArray(parsed.mods) ||
                parsed.mods.length > NEXUS_LOCAL_CATALOG_MAX_MODS ||
                parsed.mods.some(
                    mod => !mod || !Number.isSafeInteger(mod.mod_id) || mod.mod_id <= 0 || typeof mod.name !== "string"
                ) ||
                new Set(parsed.mods.map(mod => mod.mod_id)).size !== parsed.mods.length
            ) {
                discardNexusLocalCatalog();
                return null;
            }

            return {
                schema: NEXUS_LOCAL_CATALOG_SCHEMA,
                ownerId,
                updatedAt: parsed.updatedAt,
                mods: parsed.mods.map(cacheableNexusCatalogMod)
            };
        } catch {
            discardNexusLocalCatalog();
            return null;
        }
    }

    function applyNexusLocalCatalogCache(): NexusLocalCatalogCache | null {
        const cache = readNexusLocalCatalog();
        nexusLocalCatalogLoadedAt = cache?.updatedAt ?? null;
        nexusLocalCatalogCount = cache?.mods.length ?? 0;
        mods = cache?.mods ?? [];
        catalogPreviewCacheVersion += 1;
        return cache;
    }

    function persistNexusLocalCatalog(rows: NexusMod[]) {
        const ownerId = nexusAccountId();
        if (!ownerId || rows.length > NEXUS_LOCAL_CATALOG_MAX_MODS) {
            discardNexusLocalCatalog();
            return;
        }
        const cache: NexusLocalCatalogCache = {
            schema: NEXUS_LOCAL_CATALOG_SCHEMA,
            ownerId,
            updatedAt: Date.now(),
            mods: rows.map(cacheableNexusCatalogMod)
        };

        try {
            localStorage.setItem(NEXUS_LOCAL_CATALOG_KEY, JSON.stringify(cache));
            nexusLocalCatalogLoadedAt = cache.updatedAt;
            nexusLocalCatalogCount = cache.mods.length;
        } catch (error) {
            discardNexusLocalCatalog();
            console.warn("Failed to persist Nexus catalog cache", error);
        }
    }

    function clearNexusAccountState() {
        discardNexusLocalCatalog();
        catalogRequestId += 1;
        isCatalogLoading = false;
        catalogLoadingMessage = "";
        activeCatalogPreviewLoadId = null;
        catalogPreviewLoadNotices = {};
        catalogPreviewIndexes = {};
        closeModDetails();
        mods = [];
        knownNexusDetails = {};
        knownNexusPreviewUrls = {};
        catalogPreviewCacheVersion += 1;
        nexusCategories = [];
        nexusCatalogLoadedAt = null;
        nexusLatestApiRowCount = 0;
        nexusCatalogUsedLocalFallback = false;
        catalogError = "";
        endorsements = [];
        endorsementsLoaded = false;
        trackedMods = [];
        trackedModsLoaded = false;
        activeNexusEndorseId = null;
        activeNexusTrackId = null;
        activeNexusActionId = null;
    }

    function cacheableNexusCatalogMod(mod: NexusMod): NexusMod {
        const imageUrls = uniquePreviewUrls([...(mod.image_urls ?? []), mod.picture_url]).slice(0, 12);

        return {
            mod_id: Number(mod.mod_id) || 0,
            name: mod.name ?? `Nexus Mod #${mod.mod_id}`,
            summary: mod.summary,
            version: mod.version,
            author: mod.author,
            uploaded_by: mod.uploaded_by,
            picture_url: mod.picture_url ?? imageUrls[0],
            image_urls: imageUrls,
            category_id: mod.category_id,
            category_name: mod.category_name,
            category_source: mod.category_source,
            endorsement_count: mod.endorsement_count,
            mod_downloads: mod.mod_downloads,
            mod_unique_downloads: mod.mod_unique_downloads,
            created_timestamp: mod.created_timestamp,
            updated_timestamp: mod.updated_timestamp,
            created_time: mod.created_time,
            updated_time: mod.updated_time,
            loader_type: mod.loader_type
        };
    }

    function applySharedSearch(value: string) {
        if (value === nexusSearchTerm) {
            return;
        }

        handleNexusSearchInput(value, false);
    }

    function handleNexusSearchInput(value: string, emit = true) {
        nexusSearchTerm = value;
        if (emit) {
            dispatch("searchChange", value);
        }
    }

    async function refreshInventory() {
        const requestId = ++inventoryRequestId;
        const exePath = $gameExePath;
        if (!$isPathValid || !exePath || isDestroyed) {
            return;
        }

        const gameRoot = await getDirectoryPath();
        const [entries, vortex] = await Promise.all([scanInstalledInventory(gameRoot), readVortexDeployment(gameRoot)]);
        if (isDestroyed || requestId !== inventoryRequestId || exePath !== $gameExePath || !$isPathValid) {
            return;
        }
        const previousChoices = nestedDependencyChoices();
        inventory = entries;
        if (isResolvingNestedDependencies || previousChoices !== nestedDependencyChoices()) {
            clearNestedDependencyCheck();
        }
        vortexStagingPath = vortex.stagingPath;
    }

    async function refreshLocalInventoryFromUi() {
        if (!$isPathValid) {
            await dialog.message("Choose a valid Sons Of The Forest executable before scanning local mod inventory.", {
                title: "Local inventory",
                kind: "info"
            });
            return;
        }

        isRefreshingInventory = true;
        status = "Refreshing local mod inventory...";

        try {
            await refreshInventory();
            await tick();
            const sourceSummary = [
                `${inventory.length} installed`,
                `${vortexCount} Vortex`,
                `${nativeCount} native`,
                `${manualCount} manual`
            ].join(" · ");
            status = `Local inventory refreshed: ${sourceSummary}.`;
            window.setTimeout(() => {
                if (status.startsWith("Local inventory refreshed:")) {
                    status = "";
                }
            }, 6000);
        } catch (error) {
            status = "";
            await dialog.message(`${error}`, {
                title: "Local inventory",
                kind: "error"
            });
        } finally {
            isRefreshingInventory = false;
            await measureNexusLayoutAfterTick();
        }
    }

    async function connectWithNexus() {
        if (isLoading || isDisconnecting) return;
        isLoading = true;
        signInPending = true;
        signInLink = "";
        signInCode = "";
        signInFinishing = false;
        status = "Approve Modstoke on Nexus Mods, then select Continue and let your browser open the Manager.";
        try {
            const started = await beginNexusSignIn();
            if (isDestroyed) return;
            signInAttempt = started.attempt;
            if (!started.opened) signInLink = started.url;
        } catch (error) {
            if (isDestroyed) return;
            cancelSignIn();
            await dialog.message(`${error}`, { title: "Nexus sign-in", kind: "error" });
        }
    }

    // The Manager keeps the sign-in open for ten minutes; this only stops the page waiting for it.
    function cancelSignIn() {
        signInPending = false;
        signInFinishing = false;
        signInLink = "";
        signInCode = "";
        isLoading = false;
        status = "";
    }

    async function submitSignInCode() {
        const pasted = signInCode.trim();
        if (!pasted || signInCodeBusy) return;
        signInCodeBusy = true;
        try {
            await finishNexusSignInWithCode(pasted);
            if (!isDestroyed) signInCode = "";
        } catch (error) {
            if (!isDestroyed) await dialog.message(`${error}`, { title: "Nexus sign-in", kind: "warning" });
        } finally {
            signInCodeBusy = false;
        }
    }

    function clearSignInWait() {
        signInPending = false;
        signInFinishing = false;
        signInLink = "";
        signInCode = "";
    }

    function noteSignInReceived(attempt: number) {
        if (isDestroyed || !signInPending || attempt !== signInAttempt) return;
        signInFinishing = true;
        status = "Finishing the Nexus Mods sign-in...";
    }

    function noteStaleSignIn() {
        if (isDestroyed || !signInPending || signInFinishing) return;
        status =
            "Nexus Mods sent back an earlier sign-in. Approve on the Nexus Mods page that opened last, or start again.";
    }

    async function copySignInLink() {
        try {
            await navigator.clipboard.writeText(signInLink);
            signInLinkCopied = true;
            window.setTimeout(() => (signInLinkCopied = false), 2000);
        } catch (error) {
            await dialog.message(`Select the link and copy it with Ctrl+C. ${error}`, {
                title: "Nexus sign-in",
                kind: "warning"
            });
        }
    }

    function handleNexusSignedOut() {
        if (isDestroyed || !session.is_connected) return;
        nexusSessionGeneration += 1;
        catalogRequestId += 1;
        closeModDetails();
        clearNexusAccountState();
        session = {
            is_connected: false,
            error: "Nexus Mods ended the sign-in. Sign in again to keep using your account."
        };
    }

    async function finishNexusSignIn(error: string | null, attempt: number) {
        if (isDestroyed) return;
        const wasWaiting = signInPending && attempt === signInAttempt;
        if (error) {
            // An earlier attempt failing must not end the one the page waits for now.
            if (signInPending && !wasWaiting) return;
            if (wasWaiting) {
                clearSignInWait();
                isLoading = false;
                status = "";
            }
            await dialog.message(error, { title: "Nexus sign-in", kind: "error" });
            return;
        }
        // Any attempt that succeeds signs the player in, so the page stops waiting either way.
        clearSignInWait();

        isLoading = true;
        status = "Checking your Nexus Mods account...";
        const generation = ++nexusSessionGeneration;
        try {
            const nextSession = await reloadNexusSessionAfterSignIn();
            if (isDestroyed || generation !== nexusSessionGeneration) return;
            if (!nexusAccountId(nextSession))
                throw new Error(nextSession.error ?? "Nexus did not return a valid account identity.");
            clearNexusAccountState();
            session = nextSession;
            // A sign-in finished while the page was hidden loads the catalog when it is shown again.
            if (!isActive) nexusInitialized = false;
            await loadMods();
        } catch (failure) {
            if (isDestroyed || generation !== nexusSessionGeneration) return;
            await dialog.message(`${failure}`, { title: "Nexus sign-in", kind: "error" });
        } finally {
            if (!isDestroyed && generation === nexusSessionGeneration) {
                status = "";
                isLoading = false;
            }
        }
    }

    function beginManualRefreshCooldown(now = Date.now()) {
        nextManualRefreshAt = now + NEXUS_MANUAL_REFRESH_COOLDOWN_MS;
        refreshCooldownSeconds = secondsUntilManualRefresh(now);
        ensureManualRefreshCooldownTimer();
    }

    function ensureManualRefreshCooldownTimer() {
        if (refreshCooldownTimer !== null) {
            return;
        }

        refreshCooldownTimer = window.setInterval(updateManualRefreshCooldown, 1000);
    }

    function updateManualRefreshCooldown() {
        refreshCooldownSeconds = secondsUntilManualRefresh();

        if (refreshCooldownSeconds > 0) {
            if (status.startsWith("Nexus refresh available in ")) {
                status = `Nexus refresh available in ${refreshCooldownSeconds}s.`;
            }

            return;
        }

        clearManualRefreshCooldownTimer();
        if (status.startsWith("Nexus refresh available in ")) {
            status = "";
        }
    }

    function secondsUntilManualRefresh(now = Date.now()) {
        return Math.max(0, Math.ceil((nextManualRefreshAt - now) / 1000));
    }

    function clearManualRefreshCooldownTimer() {
        if (refreshCooldownTimer !== null) {
            window.clearInterval(refreshCooldownTimer);
            refreshCooldownTimer = null;
        }
    }

    function cleanupManualRefreshCooldown() {
        clearManualRefreshCooldownTimer();
        refreshCooldownSeconds = 0;
    }

    async function disconnect() {
        if (isDisconnecting) return;
        isDisconnecting = true;
        nexusSessionGeneration += 1;
        catalogRequestId += 1;
        isLoading = false;
        status = "";
        isCatalogLoading = false;
        catalogLoadingMessage = "";
        activeCatalogPreviewLoadId = null;
        catalogPreviewLoadNotices = {};
        closeModDetails();
        cancelSignIn();
        cleanupManualRefreshCooldown();
        nextManualRefreshAt = 0;
        try {
            await signOutOfNexus();
            if (isDestroyed) return;
            session = { is_connected: false };
            clearNexusAccountState();
        } catch (error) {
            if (!isDestroyed) {
                await dialog.message(nexusRequestError(error), { title: "Nexus disconnect", kind: "error" });
            }
        } finally {
            if (!isDestroyed) isDisconnecting = false;
        }
    }

    async function loadMods(view: NexusView = selectedView, forceRefresh = false) {
        if (
            !isActive ||
            !isCurrentNexusSession(nexusSessionGeneration) ||
            (isCatalogLoading && view === selectedView)
        ) {
            return;
        }

        if (forceRefresh) {
            const now = Date.now();
            const cooldownSeconds = secondsUntilManualRefresh(now);
            if (cooldownSeconds > 0) {
                refreshCooldownSeconds = cooldownSeconds;
                ensureManualRefreshCooldownTimer();
                status = `Nexus refresh available in ${cooldownSeconds}s.`;
                return;
            }

            beginManualRefreshCooldown(now);
        }

        const requestId = ++catalogRequestId;
        const generation = nexusSessionGeneration;
        const isCurrent = () =>
            isCurrentNexusSession(generation) && requestId === catalogRequestId && view === selectedView;
        if (view !== selectedView) {
            mods = [];
            nexusCatalogLoadedAt = null;
            nexusLatestApiRowCount = 0;
            nexusCatalogUsedLocalFallback = false;
            catalogError = "";
        }
        selectedView = view;
        const isAllCatalog = view === "all";
        const localCache = isAllCatalog ? applyNexusLocalCatalogCache() : null;
        isCatalogLoading = true;
        catalogLoadingMessage = forceRefresh
            ? "Refreshing Nexus catalog..."
            : localCache !== null
              ? "Syncing Nexus catalog..."
              : "Loading Nexus catalog...";

        try {
            await refreshInventory();
            if (!isCurrent() || !isActive) return;
            const response = await fetchNexusSotfMods(view, { force: forceRefresh });
            if (!isCurrent()) return;
            nexusLatestApiRowCount = response.mods.length;
            if (isAllCatalog) persistNexusLocalCatalog(response.mods);
            mods = response.mods;
            nexusCategories = response.categories;
            nexusCatalogLoadedAt = Date.now();
            nexusCatalogUsedLocalFallback = false;
            catalogError = "";
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
        } catch (error) {
            if (!isCurrent()) return;
            catalogError = nexusRequestError(error);
            const cachedSnapshot = isAllCatalog ? applyNexusLocalCatalogCache() : null;
            nexusCatalogUsedLocalFallback = cachedSnapshot !== null;
        } finally {
            if (isCurrent()) {
                catalogLoadingMessage = "";
                isCatalogLoading = false;
            }
        }

        if (!isCurrent() || !isActive || catalogError) return;
        await refreshEndorsements(forceRefresh);
        if (!isCurrent() || !isActive) return;
        await refreshTrackedMods(forceRefresh);
    }

    async function refreshEndorsements(forceRefresh = false) {
        const generation = nexusSessionGeneration;
        if (!session.is_connected) {
            endorsements = [];
            endorsementsLoaded = false;
            return;
        }

        try {
            const response = await fetchNexusUserEndorsements({ force: forceRefresh });
            if (!isCurrentNexusSession(generation)) return;
            endorsements = response.endorsements.filter(
                endorsement =>
                    !endorsement.game_domain_name || endorsement.game_domain_name.toLowerCase() === "sonsoftheforest"
            );
            endorsementsLoaded = true;
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
        } catch (error) {
            if (!isCurrentNexusSession(generation)) return;
            console.warn("Failed to refresh Nexus endorsements", error);
            endorsementsLoaded = false;
        }
    }

    async function refreshTrackedMods(forceRefresh = false) {
        const generation = nexusSessionGeneration;
        if (!session.is_connected) {
            trackedMods = [];
            trackedModsLoaded = false;
            return;
        }

        try {
            const response = await fetchNexusUserTrackedMods({ force: forceRefresh });
            if (!isCurrentNexusSession(generation)) return;
            trackedMods = response.tracked_mods.filter(
                tracked => !tracked.game_domain_name || tracked.game_domain_name.toLowerCase() === "sonsoftheforest"
            );
            trackedModsLoaded = true;
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
        } catch (error) {
            if (!isCurrentNexusSession(generation)) return;
            console.warn("Failed to refresh Nexus tracked mods", error);
            trackedModsLoaded = false;
        }
    }

    async function toggleNexusTracking(mod: NexusMod) {
        await setNexusTracking(mod.mod_id, !isNexusModTracked(mod.mod_id), mod.name);
    }

    async function toggleInstalledTracking(entry: InstalledInventoryEntry) {
        const modId = numericNexusId(entry.nexusModId);
        if (!modId) {
            return;
        }

        await setNexusTracking(modId, !isNexusModTracked(modId), entry.name);
    }

    async function toggleSelectedModTracking() {
        if (selectedMod) {
            await toggleNexusTracking(selectedMod);
        }
    }

    async function setNexusTracking(modId: number, shouldTrack: boolean, label: string) {
        const generation = nexusSessionGeneration;
        if (!isCurrentNexusSession(generation)) return;
        const confirmed = await confirmNexusWrite({
            action: shouldTrack ? "Track" : "Stop tracking",
            label,
            detail: "This updates your Nexus tracked mod list for Sons Of The Forest.",
            okLabel: shouldTrack ? "Track" : "Untrack"
        });
        if (!confirmed || !isCurrentNexusSession(generation)) {
            return;
        }

        activeNexusTrackId = modId;
        status = `${shouldTrack ? "Tracking" : "Untracking"} ${label}...`;
        let keepStatus = false;

        try {
            const response = shouldTrack ? await trackNexusSotfMod(modId) : await untrackNexusSotfMod(modId);
            if (!isCurrentNexusSession(generation)) return;
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
            markNexusModTracked(modId, shouldTrack, label);
            status = `${shouldTrack ? "Tracking" : "Stopped tracking"} ${label}.`;
            keepStatus = true;
            window.setTimeout(() => {
                if (
                    isCurrentNexusSession(generation) &&
                    status === `${shouldTrack ? "Tracking" : "Stopped tracking"} ${label}.`
                ) {
                    status = "";
                }
            }, 4500);
        } catch (error) {
            if (!isCurrentNexusSession(generation)) return;
            await dialog.message(`${error}`, {
                title: "Nexus tracking",
                kind: "error"
            });
        } finally {
            if (isCurrentNexusSession(generation)) {
                activeNexusTrackId = null;
                if (!keepStatus) status = "";
            }
        }
    }

    async function endorseNexusMod(mod: NexusMod) {
        const match = installedMatch(mod);
        if (!match) {
            await dialog.message(
                "Nexus generally only accepts endorsements for mods your account downloaded. Install or deploy the mod before endorsing it.",
                {
                    title: "Nexus endorsement",
                    kind: "info"
                }
            );
            return;
        }

        await endorseKnownNexusMod(mod.mod_id, match.version ?? mod.version, mod.name);
    }

    async function endorseSelectedMod() {
        if (selectedMod) {
            await endorseNexusMod(selectedMod);
        }
    }

    async function endorseInstalledEntry(entry: InstalledInventoryEntry) {
        const modId = numericNexusId(entry.nexusModId);
        if (!modId) {
            return;
        }

        await endorseKnownNexusMod(modId, entry.version, entry.name);
    }

    async function endorseKnownNexusMod(modId: number, version: string | undefined, label: string) {
        const generation = nexusSessionGeneration;
        if (!isCurrentNexusSession(generation)) return;
        const confirmed = await confirmNexusWrite({
            action: "Endorse",
            label,
            detail: "Nexus may require that this account downloaded the mod and may enforce its normal endorsement waiting period.",
            okLabel: "Endorse"
        });
        if (!confirmed || !isCurrentNexusSession(generation)) {
            return;
        }

        activeNexusEndorseId = modId;
        status = `Endorsing ${label}...`;
        let keepStatus = false;

        try {
            const response = await endorseNexusSotfMod(modId, version);
            if (!isCurrentNexusSession(generation)) return;
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
            markNexusModEndorsed(modId);
            status = `Endorsed ${label}.`;
            keepStatus = true;
            window.setTimeout(() => {
                if (isCurrentNexusSession(generation) && status === `Endorsed ${label}.`) {
                    status = "";
                }
            }, 4500);
        } catch (error) {
            if (!isCurrentNexusSession(generation)) return;
            await dialog.message(
                `Nexus did not accept this endorsement yet. Nexus may require the mod to be downloaded through your account, may enforce a waiting period, or may reject already-endorsed mods.\n\n${error}`,
                {
                    title: "Nexus endorsement",
                    kind: "error"
                }
            );
        } finally {
            if (isCurrentNexusSession(generation)) {
                activeNexusEndorseId = null;
                if (!keepStatus) status = "";
            }
        }
    }

    async function confirmNexusWrite(options: {
        action: string;
        label: string;
        detail: string;
        okLabel: string;
    }): Promise<boolean> {
        return await dialog.confirm(`${options.action} ${options.label}?\n\n${options.detail}`, {
            title: "Nexus account action",
            kind: "warning",
            okLabel: options.okLabel,
            cancelLabel: "Cancel"
        });
    }

    function markNexusModEndorsed(modId: number) {
        const wasEndorsed = isNexusModEndorsed(modId);
        endorsements = [
            ...endorsements.filter(endorsement => endorsement.mod_id !== modId),
            {
                mod_id: modId,
                game_domain_name: "sonsoftheforest",
                status: "endorsed",
                endorsed_at: new Date().toISOString()
            }
        ];

        if (!wasEndorsed) {
            mods = mods.map(mod =>
                mod.mod_id === modId
                    ? {
                          ...mod,
                          endorsement_count:
                              typeof mod.endorsement_count === "number"
                                  ? mod.endorsement_count + 1
                                  : mod.endorsement_count
                      }
                    : mod
            );

            if (selectedModDetails?.mod_id === modId && typeof selectedModDetails.endorsement_count === "number") {
                selectedModDetails = {
                    ...selectedModDetails,
                    endorsement_count: selectedModDetails.endorsement_count + 1
                };
            }
        }
    }

    function markNexusModTracked(modId: number, shouldTrack: boolean, label?: string) {
        if (shouldTrack) {
            trackedMods = [
                ...trackedMods.filter(tracked => tracked.mod_id !== modId),
                { mod_id: modId, game_domain_name: "sonsoftheforest", name: label }
            ];
            trackedModsLoaded = true;
            return;
        }

        trackedMods = trackedMods.filter(tracked => tracked.mod_id !== modId);
    }

    function isNexusModEndorsed(modIdValue?: number | string | null): boolean {
        const modId = numericNexusId(modIdValue);
        if (!modId) {
            return false;
        }

        return endorsements.some(endorsement => {
            const endorsementStatus = endorsement.status?.toLowerCase() ?? "";
            return endorsement.mod_id === modId && !/abstain|unendors/.test(endorsementStatus);
        });
    }

    function isNexusModTracked(modIdValue?: number | string | null): boolean {
        const modId = numericNexusId(modIdValue);
        if (!modId) {
            return false;
        }

        return trackedMods.some(tracked => tracked.mod_id === modId);
    }

    function numericNexusId(value?: number | string | null): number | null {
        if (typeof value === "number" && Number.isFinite(value) && value > 0) {
            return value;
        }

        if (typeof value === "string") {
            const parsed = Number(value.trim());
            return Number.isFinite(parsed) && parsed > 0 ? parsed : null;
        }

        return null;
    }

    async function openNexusGame() {
        await shell.open("https://www.nexusmods.com/games/sonsoftheforest");
    }

    async function openExternalTarget(target: string) {
        await shell.open(target);
    }

    async function openVortexStaging() {
        if (!vortexStagingPath) {
            await dialog.message("Vortex deployment metadata was not detected for this game folder yet.", {
                title: "Vortex staging",
                kind: "info"
            });
            return;
        }

        try {
            await openFolder(vortexStagingPath);
        } catch (error) {
            status = `Could not open Vortex staging: ${error}`;
        }
    }

    function showInstalledInventory() {
        catalogMode = "installed";
        selectedInstallFilter = "all";
    }

    function showCurrentAttention() {
        selectedInstallFilter = "attention";
    }

    function showUpdatesOrDisabled() {
        catalogMode = "installed";
        selectedInstallFilter = updateCount > 0 ? "updates" : "disabled";
    }

    function showLocalConflicts() {
        catalogMode = "installed";
        selectedInstallFilter = "conflicts";
    }

    function reviewLocalConflict(conflict: LocalConflict | null = null) {
        catalogMode = "installed";
        selectedInstallFilter = "conflicts";
        selectedInstalledSort = "attention";
        if (selectedMod) {
            closeModDetails();
        }

        const message = conflict ? `Showing conflict review for ${conflict.label}.` : "Showing local conflict review.";
        status = message;
        window.setTimeout(() => {
            if (status === message) {
                status = "";
            }
        }, 4500);
    }

    function showEndorsementQueue() {
        catalogMode = "installed";
        selectedInstallFilter = "endorsements";
        selectedInstalledSort = "attention";
    }

    function showTrackedQueue() {
        catalogMode = "online";
        selectedInstallFilter = "tracked";
        selectedNexusSort = "attention";

        if (selectedView !== "all") {
            void loadMods("all");
        }
    }

    function isActionQueueFilter(filter: InstallFilter): boolean {
        return (
            filter === "endorsements" ||
            filter === "tracked" ||
            filter === "updates" ||
            filter === "disabled" ||
            filter === "conflicts"
        );
    }

    function clearNexusFilters() {
        handleNexusSearchInput("");
        selectedNexusCategory = "all";
        selectedInstallFilter = "all";
        selectedModTypeFilter = "all";
    }

    async function openModPage(mod: NexusMod) {
        await shell.open(getNexusModPageUrl(mod));
    }

    async function openDownloadPage(mod: NexusMod) {
        await shell.open(getNexusModDownloadUrl(mod));
    }

    function catalogPreviewNotice(mod: NexusMod): string {
        return catalogPreviewLoadNotices[mod.mod_id] ?? "";
    }

    function setCatalogPreviewNotice(modId: number, notice: string) {
        catalogPreviewLoadNotices = {
            ...catalogPreviewLoadNotices,
            [modId]: notice
        };
    }

    function clearCatalogPreviewNotice(modId: number) {
        const next = { ...catalogPreviewLoadNotices };
        delete next[modId];
        catalogPreviewLoadNotices = next;
    }

    async function loadCatalogPreview(mod: NexusMod, event: Event) {
        event.preventDefault();
        event.stopPropagation();

        if (!isCurrentNexusSession(nexusSessionGeneration) || activeCatalogPreviewLoadId === mod.mod_id) {
            return;
        }

        const generation = nexusSessionGeneration;
        activeCatalogPreviewLoadId = mod.mod_id;
        setCatalogPreviewNotice(mod.mod_id, "Loading");

        try {
            const details = await fetchNexusModDetails(mod.mod_id);
            if (!isCurrentNexusSession(generation)) return;
            const mergedDetails = {
                ...mod,
                ...details,
                mod_id: details.mod_id ?? mod.mod_id
            };
            rememberNexusDetails(mergedDetails);
            const previewUrls = catalogPreviewUrlsFromLoadedDetails(mergedDetails, null, []);

            if (previewUrls.length === 0) {
                setCatalogPreviewNotice(mod.mod_id, "No preview");
                return;
            }

            clearCatalogPreviewNotice(mod.mod_id);
            catalogPreviewIndexes = {
                ...catalogPreviewIndexes,
                [mod.mod_id]: 0
            };
            rememberNexusPreviewUrls(mod.mod_id, previewUrls);
        } catch {
            if (isCurrentNexusSession(generation)) setCatalogPreviewNotice(mod.mod_id, "Preview failed");
        } finally {
            if (isCurrentNexusSession(generation) && activeCatalogPreviewLoadId === mod.mod_id) {
                activeCatalogPreviewLoadId = null;
            }
        }
    }

    async function handleCatalogThumbnailClick(mod: NexusMod, previewUrls: string[], event: MouseEvent) {
        if (previewUrls.length === 0) {
            await loadCatalogPreview(mod, event);
            return;
        }

        await openModDetails(mod);
    }

    function catalogPreviewUrls(mod: NexusMod, cacheVersion = catalogPreviewCacheVersion): string[] {
        void cacheVersion;
        const detail = knownNexusDetails[mod.mod_id];
        return uniquePreviewUrls([
            ...(mod.image_urls ?? []),
            mod.picture_url,
            ...(detail?.image_urls ?? []),
            detail?.picture_url,
            ...(knownNexusPreviewUrls[mod.mod_id] ?? [])
        ]);
    }

    function catalogPreviewIndex(mod: NexusMod, urls: string[]): number {
        if (urls.length === 0) {
            return 0;
        }

        const current = catalogPreviewIndexes[mod.mod_id] ?? 0;
        return current >= 0 && current < urls.length ? current : 0;
    }

    function catalogPreviewImage(mod: NexusMod, urls: string[]): string {
        return urls[catalogPreviewIndex(mod, urls)] ?? NEXUS_PLACEHOLDER_IMAGE;
    }

    function selectedDetailPreviewUrls(): string[] {
        if (!selectedMod) {
            return [];
        }

        return uniquePreviewUrls([
            ...(selectedMod.image_urls ?? []),
            selectedMod.picture_url,
            ...(selectedModDetails?.image_urls ?? []),
            selectedModDetails?.picture_url,
            ...selectedRichTextPreviewUrls()
        ]);
    }

    function selectedRichTextPreviewUrls(): string[] {
        const sources = [
            selectedModDetails?.description,
            selectedNexusFile?.description,
            selectedNexusFile?.changelog_html,
            ...selectedChangelogs.map(changelog => changelog.changes)
        ];
        return uniquePreviewUrls(sources.flatMap(source => nexusRichTextImageUrls(source)));
    }

    function selectedDetailPreviewIndexValue(urls: string[]): number {
        if (urls.length === 0) {
            return 0;
        }

        return selectedDetailPreviewIndex >= 0 && selectedDetailPreviewIndex < urls.length
            ? selectedDetailPreviewIndex
            : 0;
    }

    function selectedDetailPreviewImage(urls: string[]): string {
        return urls[selectedDetailPreviewIndexValue(urls)] ?? NEXUS_DETAIL_PLACEHOLDER_IMAGE;
    }

    function selectedDetailDescriptionSource(): string | undefined {
        return selectedModDetails?.description ?? selectedModDetails?.summary ?? selectedMod?.summary;
    }

    function selectedAuthorRequirementSources(): AuthorRequirementSource[] {
        const sources = [
            { key: "description", label: "Description", value: selectedDetailDescriptionSource() },
            { key: "selected-file-notes", label: "Selected file notes", value: selectedNexusFile?.description },
            {
                key: "selected-file-changelog",
                label: "Selected file changelog",
                value: selectedNexusFile?.changelog_html
            },
            ...selectedChangelogs.map((changelog, index) => ({
                key: `mod-changelog-${changelog.version ?? index}`,
                label: changelog.version ? `Mod changelog ${changelog.version}` : `Mod changelog ${index + 1}`,
                value: changelog.changes
            }))
        ];
        const seen = new Set<string>();
        return sources
            .map(source => ({ ...source, value: source.value?.trim() ?? "" }))
            .filter((source): source is AuthorRequirementSource => Boolean(source.value))
            .filter(source => {
                const key = source.value.replace(/\s+/g, " ").slice(0, 300);
                if (seen.has(key)) {
                    return false;
                }

                seen.add(key);
                return true;
            });
    }

    function selectedDetailDescriptionText(): string {
        return (
            plainText(selectedDetailDescriptionSource()) ||
            (detailErrors.description
                ? "Retry the description or open the Nexus page to review the author's instructions."
                : detailLoadingSections.includes("description")
                  ? "Loading the mod description..."
                  : NEXUS_DESCRIPTION_FALLBACK)
        );
    }

    function selectedDetailDescriptionMarkup(): string {
        return renderNexusRichText(selectedDetailDescriptionSource(), selectedDetailDescriptionText());
    }

    function shouldOfferDetailDescriptionToggle(description: string, source?: string): boolean {
        const normalized = normalizeNexusMarkup(source);
        const structuralWeight =
            (normalized.match(/\[\*\]/g)?.length ?? 0) +
            (normalized.match(
                /\[(?:img|quote|code|spoiler|heading|h[1-6]|hr|youtube|video|table|tr|olist|indent|columns|cols|tabs|note|info|warning|important|tip)\b/gi
            )?.length ?? 0) *
                2;
        return description.length > 900 || description.split("\n").length > 12 || structuralWeight >= 8;
    }

    function cycleCatalogPreview(mod: NexusMod, urls: string[], step: number, event: MouseEvent) {
        event.stopPropagation();
        if (urls.length < 2) {
            return;
        }

        const current = catalogPreviewIndex(mod, urls);
        catalogPreviewIndexes = {
            ...catalogPreviewIndexes,
            [mod.mod_id]: (current + step + urls.length) % urls.length
        };
    }

    async function openCatalogPreviewImage(mod: NexusMod, urls: string[], event: MouseEvent) {
        event.stopPropagation();
        const url = urls[catalogPreviewIndex(mod, urls)];
        if (!url) {
            return;
        }

        await shell.open(url);
    }

    function cycleSelectedDetailPreview(urls: string[], step: number, event: MouseEvent) {
        event.stopPropagation();
        if (urls.length < 2) {
            return;
        }

        const current = selectedDetailPreviewIndexValue(urls);
        selectedDetailPreviewIndex = (current + step + urls.length) % urls.length;
    }

    function selectSelectedDetailPreview(index: number) {
        if (index < 0 || index >= currentDetailPreviewUrls.length) {
            return;
        }

        selectedDetailPreviewIndex = index;
    }

    async function openSelectedDetailPreviewImage(event: MouseEvent) {
        event.stopPropagation();
        const url = currentDetailPreviewUrls[currentDetailPreviewIndex];
        if (!url) {
            return;
        }

        await shell.open(url);
    }

    function handleNexusImageError(event: Event, fallback = NEXUS_PLACEHOLDER_IMAGE) {
        const image = event.currentTarget instanceof HTMLImageElement ? event.currentTarget : null;
        if (!image || image.src === fallback) {
            return;
        }

        image.src = fallback;
    }

    // A loose BepInEx plugin's package path is the DLL itself, so open the folder it sits in.
    async function openInventoryLocation(entry: InstalledInventoryEntry) {
        const location = entry.packagePath ?? entry.assemblyPath;
        try {
            const target = !location
                ? await getDirectoryPath()
                : location === entry.assemblyPath
                  ? await dirname(location)
                  : location;
            await openFolder(target);
        } catch (error) {
            status = `Could not open the folder for ${entry.name}: ${error}`;
        }
    }

    async function openInstalledEntryDetails(entry: InstalledInventoryEntry) {
        const mod = nexusModForInstalledEntry(entry);
        if (mod) {
            await openModDetails(mod);
        }
    }

    async function openConflictEntryDetails(entry: InstalledInventoryEntry) {
        const mod = nexusModForInstalledEntry(entry);
        if (mod) {
            await openModDetails(mod, { pushCurrent: !!selectedMod });
        }
    }

    async function openModDetails(mod: NexusMod, options: { pushCurrent?: boolean } = {}) {
        if (!isCurrentNexusSession(nexusSessionGeneration)) return;
        detailGeneration += 1;
        if (options.pushCurrent && selectedMod && selectedMod.mod_id !== mod.mod_id) {
            detailBackStack = [...detailBackStack, selectedModDetails ?? selectedMod].slice(-8);
        }

        selectedMod = mod;
        selectedModDetails = mod;
        selectedDetailPreviewIndex = 0;
        detailDescriptionExpanded = false;
        selectedModFiles = [];
        selectedFileId = null;
        selectedFileListFilter = "all";
        selectedInstallPlacement = "auto";
        selectedDependencies = [];
        selectedDependencyMessage = "";
        clearNestedDependencyCheck();
        selectedChangelogs = [];
        detailErrors = { description: "", files: "", changelog: "" };
        detailLoadingSections = [];

        await Promise.all([
            loadDetailSection("description"),
            loadDetailSection("files"),
            loadDetailSection("changelog")
        ]);
    }

    async function loadDetailSection(section: DetailLoadSection, forceRefresh = false) {
        const mod = selectedMod;
        if (!mod || !isCurrentNexusSession(nexusSessionGeneration) || detailLoadingSections.includes(section)) return;

        const generation = detailGeneration;
        const sessionGeneration = nexusSessionGeneration;
        const isCurrent = () =>
            isCurrentNexusSession(sessionGeneration) && generation === detailGeneration && selectedMod === mod;
        detailLoadingSections = [...detailLoadingSections, section];

        try {
            let dependencyFileId: number | null = null;
            if (section === "description") {
                const details = await fetchNexusModDetails(mod.mod_id, { force: forceRefresh });
                if (!isCurrent()) return;
                const mergedDetails = { ...selectedModDetails, ...details, mod_id: details.mod_id ?? mod.mod_id };
                const fileVersion = preferredNexusFileVersion(selectedModFiles);
                selectedModDetails = fileVersion ? { ...mergedDetails, version: fileVersion } : mergedDetails;
                rememberNexusDetails(selectedModDetails);
            } else if (section === "files") {
                const response = await fetchNexusModFiles(mod.mod_id, { force: forceRefresh });
                if (!isCurrent()) return;
                const previousFileId = selectedFileId;
                selectedModFiles = response.files;
                const preferredFile =
                    response.files.find(file => file.file_id === previousFileId) ??
                    pickRecommendedNexusFile(response.files) ??
                    response.files[0] ??
                    null;
                selectedFileId = preferredFile?.file_id ?? null;
                const fileVersion = preferredNexusFileVersion(response.files);
                if (fileVersion && selectedModDetails) {
                    selectedModDetails = { ...selectedModDetails, version: fileVersion };
                    if (knownNexusDetails[mod.mod_id]) rememberNexusDetails(selectedModDetails);
                }
                session = { ...session, rate_limit: response.rate_limit };
                if (selectedFileId !== previousFileId) dependencyFileId = selectedFileId;
            } else {
                const response = await fetchNexusModChangelogs(mod.mod_id, { force: forceRefresh });
                if (!isCurrent()) return;
                selectedChangelogs = response.changelogs.slice(0, 5);
            }

            detailErrors = { ...detailErrors, [section]: "" };
            rememberNexusPreviewUrls(
                mod.mod_id,
                catalogPreviewUrlsFromLoadedDetails(
                    selectedModDetails ?? mod,
                    selectedModFiles.find(file => file.file_id === selectedFileId) ?? null,
                    selectedChangelogs
                )
            );
            if (dependencyFileId !== null && isActive) {
                void loadDependenciesForFile(dependencyFileId);
            }
        } catch (error) {
            if (isCurrent()) detailErrors = { ...detailErrors, [section]: nexusRequestError(error) };
        } finally {
            if (isCurrent()) {
                detailLoadingSections = detailLoadingSections.filter(pending => pending !== section);
            }
        }
    }

    async function retryDetailSection(section: DetailLoadSection) {
        const generation = detailGeneration;
        const retryButton = document.activeElement;
        await loadDetailSection(section, true);
        await tick();
        if (
            isDestroyed ||
            generation !== detailGeneration ||
            document.activeElement !== document.body ||
            !(retryButton instanceof HTMLButtonElement)
        )
            return;

        const sectionElement = {
            description: detailDescriptionSectionElement,
            files: detailFilesSectionElement,
            changelog: detailChangelogSectionElement
        }[section];
        (retryButton.isConnected ? retryButton : sectionElement)?.focus({ preventScroll: true });
    }

    function scrollDetailSection(target: DetailSectionTarget) {
        const element = {
            description: detailDescriptionSectionElement,
            files: detailFilesSectionElement,
            dependencies: detailDependenciesSectionElement,
            plan: detailInstallPlanSectionElement,
            changelog: detailChangelogSectionElement,
            deployment: detailFooterElement
        }[target];

        element?.focus({ preventScroll: true });
        element?.scrollIntoView({ block: "start", behavior: "smooth" });
    }

    function describeDetailDependencyNav(
        issueCount: number,
        reviewCount: number,
        apiCount: number,
        nestedCount: number,
        authorCount: number,
        authorWarningCount: number,
        pendingCheckLabel: string
    ): string {
        if (issueCount > 0) {
            return `${issueCount} issue${issueCount === 1 ? "" : "s"}`;
        }

        if (authorWarningCount > 0) {
            const remainingReviewCount = Math.max(0, reviewCount - authorWarningCount);
            return remainingReviewCount > 0
                ? `${authorWarningCount} warning · ${remainingReviewCount} review`
                : `${authorWarningCount} warning`;
        }

        if (reviewCount > 0) {
            return `${reviewCount} review`;
        }

        if (pendingCheckLabel) {
            return pendingCheckLabel;
        }

        const total = apiCount + nestedCount + authorCount;
        return total > 0 ? `${total} listed` : "None listed";
    }

    function rememberNexusDetails(details: NexusMod) {
        if (!details.mod_id) {
            return;
        }

        const mergedDetails = {
            ...(knownNexusDetails[details.mod_id] ?? {}),
            ...details
        };
        knownNexusDetails = {
            ...knownNexusDetails,
            [details.mod_id]: mergedDetails
        };

        mods = mods.map(mod => (mod.mod_id === details.mod_id ? { ...mod, ...mergedDetails } : mod));
    }

    function rememberNexusPreviewUrls(modId: number | undefined, urls: string[]) {
        if (!modId || urls.length === 0) {
            return;
        }

        const merged = uniquePreviewUrls([...(knownNexusPreviewUrls[modId] ?? []), ...urls]);
        if (previewUrlListsEqual(knownNexusPreviewUrls[modId] ?? [], merged)) {
            return;
        }

        knownNexusPreviewUrls = {
            ...knownNexusPreviewUrls,
            [modId]: merged
        };
        catalogPreviewCacheVersion += 1;
    }

    function catalogPreviewUrlsFromLoadedDetails(
        details: NexusMod,
        file: NexusModFile | null,
        changelogs: NexusModChangelog[]
    ): string[] {
        const richTextSources = [
            details.description,
            file?.description,
            file?.changelog_html,
            ...changelogs.map(changelog => changelog.changes)
        ];
        return uniquePreviewUrls([
            ...(details.image_urls ?? []),
            details.picture_url,
            ...richTextSources.flatMap(source => nexusRichTextImageUrls(source))
        ]);
    }

    function previewUrlListsEqual(left: string[], right: string[]): boolean {
        return left.length === right.length && left.every((value, index) => value === right[index]);
    }

    function preferredNexusFileVersion(files: NexusModFile[]): string | undefined {
        const recommended = pickRecommendedNexusFile(files) ?? files[0];
        return recommended?.mod_version ?? recommended?.version;
    }

    function fileVersionLabel(file: NexusModFile): string {
        return file.mod_version ?? file.version ?? "-";
    }

    function closeModDetails() {
        detailGeneration += 1;
        detailLoadingSections = [];
        detailErrors = { description: "", files: "", changelog: "" };
        selectedMod = null;
        selectedModDetails = null;
        selectedDetailPreviewIndex = 0;
        detailDescriptionExpanded = false;
        selectedModFiles = [];
        selectedFileId = null;
        selectedFileListFilter = "all";
        selectedDependencies = [];
        selectedDependencyMessage = "";
        clearNestedDependencyCheck();
        selectedChangelogs = [];
        detailBackStack = [];
    }

    async function openPreviousDetail() {
        const previous = detailBackStack[detailBackStack.length - 1];
        if (!previous) {
            return;
        }

        detailBackStack = detailBackStack.slice(0, -1);
        await openModDetails(previous);
    }

    async function selectNexusFile(fileId: number) {
        selectedFileId = fileId;
        clearNestedDependencyCheck();
        await loadDependenciesForFile(fileId);
    }

    async function selectRecommendedNexusFile() {
        if (!recommendedNexusFile || selectedFileId === recommendedNexusFile.file_id) {
            return;
        }

        const generation = detailGeneration;
        const fileId = recommendedNexusFile.file_id;
        await selectNexusFile(fileId);
        if (generation !== detailGeneration || selectedFileId !== fileId) {
            return;
        }
        selectedFileListFilter = "selected";
        await tick();
        if (generation === detailGeneration && selectedFileId === fileId) {
            scrollDetailSection("files");
        }
    }

    async function loadDependenciesForFile(fileId: number) {
        if (!isActive || !isCurrentNexusSession(nexusSessionGeneration)) return;
        const generation = detailGeneration;
        const requestId = ++dependencyRequestId;
        const mod = selectedMod;
        const isCurrent = () =>
            generation === detailGeneration &&
            requestId === dependencyRequestId &&
            selectedMod === mod &&
            selectedFileId === fileId;
        selectedDependencies = [];
        selectedDependencyMessage = "Checking Nexus dependency metadata...";
        clearNestedDependencyCheck();
        const selectedFile = selectedModFiles.find(file => file.file_id === fileId);
        try {
            const response = await fetchNexusFileDependencies(fileId, {
                nexusFileId: selectedFile?.nexus_file_id
            });
            if (!isCurrent()) {
                return;
            }
            selectedDependencies = response.dependencies;
            selectedDependencyMessage =
                response.dependencies.length > 0
                    ? `${response.dependencies.length} API-listed ${response.dependencies.length === 1 ? "dependency" : "dependencies"} returned for this file.`
                    : "Nexus returned no API dependency rows for this file.";
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
        } catch (error) {
            if (!isCurrent()) {
                return;
            }
            selectedDependencies = [];
            selectedDependencyMessage = `Dependency lookup failed: ${error}`;
        }
    }

    function clearNestedDependencyCheck() {
        nestedDependencyRequestId += 1;
        nestedDependencyTraversal = null;
        isResolvingNestedDependencies = false;
    }

    function nestedDependencyCheckAvailable(): boolean {
        return resolvedDependencies.some(canCheckNestedDependency);
    }

    function dependencyForNestedCheck(dependency: NexusModDependency): NexusModDependency {
        return resolveDependencyStatus(dependency).selectedCandidate ?? dependency;
    }

    function nestedDependencyChoices(): string {
        return JSON.stringify(
            [...selectedDependencies, ...nestedDependencySources.map(source => source.dependency)]
                .filter(dependency => dependency.candidates)
                .map(dependency => {
                    const selected = resolveDependencyStatus(dependency).selectedCandidate;
                    return [dependency.id, selected?.file_id, selected?.nexus_file_id];
                })
        );
    }

    function canCheckNestedDependency(dependency: NexusModDependency): boolean {
        const selected = dependencyForNestedCheck(dependency);
        return (
            !selected.candidates &&
            !(selected.version_requirement && !selected.version) &&
            typeof selected.file_id === "number"
        );
    }

    function nestedDependencyStatusLabel(source: ResolvedNestedDependency): string {
        return dependencyStatusLabel(source.dependency);
    }

    function describeNestedDependencyTraversal(traversal: NestedDependencyTraversal | null): string {
        if (!traversal) {
            return "";
        }

        const checked = `${traversal.checkedFiles} dependency file${traversal.checkedFiles === 1 ? "" : "s"} checked`;
        const found = `${traversal.sources.length} nested dependency row${traversal.sources.length === 1 ? "" : "s"} found`;
        if (traversal.status === "complete") {
            return `${checked}; ${found}. All selected dependency files have been checked. Review any unresolved alternatives and author requirements below.`;
        }

        const remaining = `${traversal.pending.length} discovered file${traversal.pending.length === 1 ? " remains" : "s remain"} unchecked`;
        if (traversal.status === "failed") {
            return `${checked}; ${remaining}. Check stopped: ${traversal.error}. Retry to continue from this file.`;
        }

        return `${checked}; ${found}; ${remaining}. Continue to check the next batch. Deeper files may reveal more requirements.`;
    }

    async function resolveNestedDependencies() {
        if (
            !isActive ||
            !isCurrentNexusSession(nexusSessionGeneration) ||
            isResolvingNestedDependencies ||
            !nestedDependencyCheckAvailable() ||
            nestedDependencyTraversal?.status === "complete"
        ) {
            return;
        }

        const traversal =
            nestedDependencyTraversal ??
            createNestedDependencyTraversal(resolvedDependencies.map(dependencyForNestedCheck));
        const requestId = ++nestedDependencyRequestId;
        isResolvingNestedDependencies = true;
        try {
            const result = await advanceNestedDependencyTraversal(
                traversal,
                () => isActive && requestId === nestedDependencyRequestId,
                dependencyForNestedCheck
            );
            if (!result || requestId !== nestedDependencyRequestId) {
                return;
            }

            nestedDependencyTraversal = result;
            session = { ...session, rate_limit: result.rateLimit ?? session.rate_limit };
        } finally {
            if (requestId === nestedDependencyRequestId) {
                isResolvingNestedDependencies = false;
            }
        }
    }

    async function installSelectedFileWithVortex() {
        if (!selectedMod || !selectedNexusFile) {
            return;
        }

        await sendFileToVortex(selectedMod, selectedNexusFile);
    }

    async function openSelectedModPage() {
        if (selectedMod) {
            await openModPage(selectedMod);
        }
    }

    async function openSelectedDownloadPage() {
        if (selectedMod) {
            await openDownloadPage(selectedMod);
        }
    }

    async function openSelectedModTab(tab: NexusSurfaceTab) {
        if (!selectedMod) {
            return;
        }

        await shell.open(`${getNexusModPageUrl(selectedMod)}?tab=${tab}`);
    }

    function buildNexusSurfaceLinks(description: string, fileCount: number, previewCount: number): NexusSurfaceLink[] {
        return [
            {
                key: "description",
                label: "Description",
                status: description ? "In manager" : "Nexus",
                title: description
                    ? "Open the Nexus Description tab. A sanitized formatted copy is already shown in this drawer."
                    : "Open the Nexus Description tab."
            },
            {
                key: "files",
                label: "Files",
                status: fileCount > 0 ? `${fileCount} file${fileCount === 1 ? "" : "s"}` : "Nexus",
                title:
                    fileCount > 0
                        ? `Open Nexus Files. The manager is showing ${fileCount} API-returned file choice${fileCount === 1 ? "" : "s"} here.`
                        : "Open Nexus Files. No file choices were returned to the manager yet."
            },
            {
                key: "images",
                label: "Images",
                status: previewCount > 0 ? `${previewCount} preview${previewCount === 1 ? "" : "s"}` : "Nexus",
                title:
                    previewCount > 0
                        ? `Open the Nexus Images tab. The manager currently has ${previewCount} API-returned preview image${previewCount === 1 ? "" : "s"}; the full gallery stays on Nexus.`
                        : "Open the Nexus Images tab. The current API payload did not include preview images for the drawer."
            },
            {
                key: "posts",
                label: "Posts",
                status: "Nexus",
                title: "Open Nexus Posts. The supported API surfaces used by this manager do not expose comments/posts here, so the app links instead of scraping."
            },
            {
                key: "bugs",
                label: "Bugs",
                status: "Nexus",
                title: "Open Nexus Bugs. The supported API surfaces used by this manager do not expose bug threads here, so the app links instead of scraping."
            }
        ];
    }

    async function installRecommendedWithVortex(mod: NexusMod) {
        const generation = nexusSessionGeneration;
        if (!isActive || !isCurrentNexusSession(generation)) return;
        activeNexusActionId = mod.mod_id;
        status = `Preparing ${mod.name} for Vortex...`;

        try {
            const response = await fetchNexusModFiles(mod.mod_id);
            if (!isActive || !isCurrentNexusSession(generation)) return;
            session = {
                ...session,
                rate_limit: response.rate_limit
            };
            const file = pickRecommendedNexusFile(response.files);
            if (!file) {
                await dialog.message(
                    "Nexus did not return an installable file for this mod. Open the details page and review the files manually.",
                    {
                        title: "Vortex install",
                        kind: "info"
                    }
                );
                return;
            }

            await sendFileToVortex(mod, file);
        } catch (error) {
            if (!isCurrentNexusSession(generation)) return;
            await dialog.message(`${error}`, {
                title: "Vortex install",
                kind: "error"
            });
        } finally {
            if (isCurrentNexusSession(generation)) {
                status = "";
                activeNexusActionId = null;
            }
        }
    }

    // The download link is Nexus's to issue. Its page for the file has the mod manager download
    // button, which hands the file to Vortex for free and Premium accounts alike.
    async function sendFileToVortex(mod: NexusMod, file: NexusModFile) {
        try {
            await shell.open(getNexusFileDownloadUrl(mod, file));
        } catch (error) {
            status = `Could not open the Nexus download page for ${mod.name}: ${error}`;
            return;
        }
        status = `Opened the Nexus download page for ${mod.name} (${file.name}). Confirm the download there and Nexus hands it to Vortex, then refresh inventory.`;
        window.setTimeout(() => {
            if (status.startsWith("Opened the Nexus download page")) {
                status = "";
            }
        }, 7000);
    }

    async function toggleMatchedMod(match: InstalledInventoryEntry, event: Event) {
        const checked = (event.currentTarget as HTMLInputElement).checked;
        try {
            await setInventoryEntryEnabled(match, checked);
            await refreshInventory();
        } catch (error) {
            await dialog.message(`${error}`, {
                title: "Mod state",
                kind: "info"
            });
        }
    }

    async function setConflictEntryState(entry: InstalledInventoryEntry, shouldEnable: boolean) {
        const key = inventoryEntryKey(entry);
        activeConflictEntryKey = key;

        try {
            await setInventoryEntryEnabled(entry, shouldEnable);
            await refreshInventory();
        } catch (error) {
            await dialog.message(`${error}`, {
                title: "Conflict state",
                kind: "info"
            });
        } finally {
            if (activeConflictEntryKey === key) {
                activeConflictEntryKey = null;
            }
        }
    }

    function installedMatch(mod: NexusMod): InstalledInventoryEntry | null {
        return findMatchingInstall(inventory, mod.name, mod.mod_id);
    }

    function resolveDependencyStatus(dependency: NexusModDependency): ResolvedDependency {
        if (dependency.candidates) {
            const candidates = dependency.candidates.map(resolveDependencyStatus);
            const installed = candidates.find(candidate => candidate.status === "installed");
            if (installed) {
                return {
                    ...installed,
                    id: dependency.id,
                    candidates: dependency.candidates,
                    selectedCandidate: dependency.candidates[candidates.indexOf(installed)]
                };
            }

            return {
                ...dependency,
                match: candidates.find(candidate => candidate.match)?.match ?? null,
                status: "review"
            };
        }

        const match = findMatchingInstall(inventory, dependency.mod_name, dependency.mod_id, [
            dependency.file_name ?? "",
            dependency.group_name ?? "",
            dependency.id ?? ""
        ]);

        if (!match) {
            return { ...dependency, match: null, status: "missing" };
        }

        if (!match.enabled) {
            return { ...dependency, match, status: "review" };
        }

        if (dependency.version_requirement && !dependency.version) {
            return { ...dependency, match, status: "review" };
        }

        if (dependency.version && !match.version) {
            return { ...dependency, match, status: "review" };
        }

        if (dependency.version && versionsDiffer(match.version, dependency.version)) {
            return { ...dependency, match, status: "version-mismatch" };
        }

        return { ...dependency, match, status: "installed" };
    }

    function dependencySummaryLabel(): string {
        if (selectedDependencyLookupState === "checking") {
            return "Checking API rows";
        }
        if (selectedDependencyLookupState === "failed") {
            return "Lookup failed";
        }

        if (resolvedDependencies.length === 0 && resolvedNestedDependencies.length === 0) {
            if (selectedAuthorRequirements.length > 0) {
                return authorRequirementSummaryLabel();
            }

            return "None listed";
        }

        if (totalDependencyIssueCount > 0) {
            return `${totalDependencyIssueCount} need attention`;
        }

        if (totalDependencyReviewCount > 0) {
            return `${totalDependencyReviewCount} review`;
        }

        if (nestedDependencyCheckPending) {
            return nestedDependencyProgressLabel;
        }

        return "Ready";
    }

    function apiDependencyReadinessLabel(): string {
        if (resolvedDependencies.length === 0) {
            switch (installPlanDependencyLookupState(selectedDependencyMessage)) {
                case "checking":
                    return "Checking API rows";
                case "failed":
                    return "Lookup failed";
                case "empty":
                    return "No API rows returned";
                default:
                    return "No API rows listed";
            }
        }

        const parts = dependencyReadinessParts(
            dependencyInstalledCount,
            dependencyMissingCount,
            dependencyMismatchCount,
            dependencyReviewCount
        );
        return parts.length > 0 ? parts.join(" · ") : "Ready";
    }

    function authorRequirementReadinessLabel(): string {
        if (selectedAuthorRequirements.length === 0) {
            return "No author hints";
        }

        return authorRequirementSummaryLabel();
    }

    function authorRequirementSummaryLabel(): string {
        const parts: string[] = [];
        if (authorRequirementWarningCount > 0) {
            parts.push(`${authorRequirementWarningCount} warning`);
        }

        if (authorRequirementReviewCount > 0) {
            parts.push(`${authorRequirementReviewCount} review`);
        }

        if (authorRequirementDetectedCount > 0) {
            parts.push(`${authorRequirementDetectedCount} detected`);
        }

        return parts.length > 0 ? parts.join(" · ") : "No author hints";
    }

    function nestedDependencyReadinessLabel(): string {
        if (nestedDependencyCheckPending) {
            return nestedDependencyProgressLabel;
        }

        if (resolvedNestedDependencies.length > 0) {
            const parts = dependencyReadinessParts(
                nestedDependencyInstalledCount,
                nestedDependencyMissingCount,
                nestedDependencyMismatchCount,
                nestedDependencyReviewCount
            );
            return parts.length > 0 ? parts.join(" · ") : "Ready";
        }

        return nestedDependencyProgressLabel;
    }

    function buildDeploymentChecklistItems(): DeploymentChecklistItem[] {
        const dependencyLookupState = installPlanDependencyLookupState(selectedDependencyMessage);
        const hasDependencyReview =
            totalDependencyIssueCount > 0 ||
            totalDependencyReviewCount > 0 ||
            dependencyLookupState === "checking" ||
            dependencyLookupState === "failed" ||
            nestedDependencyCheckPending;
        const hasPlacementReview =
            selectedInstallPlacement === "manual-review" ||
            selectedInstallPlan.notes.some(note => /placement override|manual placement/i.test(note));
        const hasDeploymentReview =
            !vortexStagingPath ||
            !!selectedInstallConflict ||
            !!(selectedInstallMatch && !selectedInstallMatch.enabled);

        return [
            {
                key: "file",
                label: "File",
                value: selectedNexusFile ? (isReviewNexusFile(selectedNexusFile) ? "Review" : "Ready") : "Choose",
                detail: selectedNexusFile
                    ? `${selectedInstallFileLabel}. ${selectedFileReadinessText}`
                    : "Choose a Nexus file before handing it to Vortex.",
                tone: selectedNexusFile ? (isReviewNexusFile(selectedNexusFile) ? "review" : "ready") : "blocked",
                target: "files"
            },
            {
                key: "dependencies",
                label: "Deps",
                value: deploymentDependencyChecklistValue(),
                detail: `${apiDependencyReadinessText} · ${authorRequirementReadinessText} · ${nestedDependencyReadinessText}`,
                tone: hasDependencyReview ? "review" : "ready",
                target: "dependencies"
            },
            {
                key: "target",
                label: "Target",
                value: selectedInstallPlan.placement,
                detail: `Target ${selectedInstallPlan.target}. Action ${selectedInstallPlan.action}.`,
                tone: selectedInstallPlan.tone === "blocked" ? "blocked" : hasPlacementReview ? "review" : "ready",
                target: "plan"
            },
            {
                key: "deploy",
                label: "Deploy",
                value: selectedInstallConflict ? "Conflict" : vortexStagingPath ? "Vortex" : "Review",
                detail: selectedInstallConflict
                    ? `Local conflict across ${selectedInstallConflict.entries.length} matching installs.`
                    : vortexStagingPath
                      ? `Vortex staging detected at ${vortexStagingPath}.`
                      : "Vortex deployment metadata was not detected in this game folder yet.",
                tone: hasDeploymentReview ? "review" : "ready",
                target: selectedInstallConflict ? "deployment" : "plan"
            }
        ];
    }

    function deploymentDependencyChecklistValue(): string {
        if (totalDependencyIssueCount > 0) {
            return `${totalDependencyIssueCount} issue${totalDependencyIssueCount === 1 ? "" : "s"}`;
        }

        const reviewParts: string[] = [];
        if (authorRequirementWarningCount > 0) {
            reviewParts.push(`${authorRequirementWarningCount} warn`);
        }

        const nonWarningReviewCount = Math.max(0, totalDependencyReviewCount - authorRequirementWarningCount);
        if (nonWarningReviewCount > 0) {
            reviewParts.push(`${nonWarningReviewCount} rev`);
        }

        if (reviewParts.length > 0) {
            return reviewParts.join(" · ");
        }

        if (nestedDependencyCheckPending) {
            return nestedDependencyProgressLabel;
        }

        const lookupState = installPlanDependencyLookupState(selectedDependencyMessage);
        if (lookupState === "checking" || lookupState === "failed") {
            return lookupState === "checking" ? "Checking" : "Failed";
        }

        if (
            resolvedDependencies.length > 0 ||
            resolvedNestedDependencies.length > 0 ||
            authorRequirementDetectedCount > 0
        ) {
            return "Ready";
        }

        return "None";
    }

    function dependencyReadinessParts(
        installedCount: number,
        missingCount: number,
        mismatchCount: number,
        reviewCount: number
    ): string[] {
        const parts: string[] = [];
        if (installedCount > 0) {
            parts.push(`${installedCount} installed`);
        }

        if (missingCount > 0) {
            parts.push(`${missingCount} missing`);
        }

        if (mismatchCount > 0) {
            parts.push(`${mismatchCount} version`);
        }

        if (reviewCount > 0) {
            parts.push(`${reviewCount} review`);
        }

        return parts;
    }

    function dependencyStatusLabel(dependency: ResolvedDependency): string {
        if (dependency.candidates && !dependency.selectedCandidate) {
            return dependency.candidates.length > 0
                ? "Choose one compatible file below; no enabled installed candidate satisfies this requirement."
                : "Nexus returned this requirement without a compatible file. Review the author's requirements.";
        }
        if (dependency.match && !dependency.match.enabled) {
            return "Installed but disabled; enable this dependency before using the mod.";
        }

        switch (dependency.status) {
            case "installed":
                return dependency.match
                    ? `Installed: ${describeInstallSource(dependency.match)}${dependency.version_requirement ? `; ${dependency.version_requirement}` : ""}`
                    : "Installed";
            case "version-mismatch":
                return `Version mismatch: installed ${dependency.match?.version ?? "unknown"}; wants ${dependency.version ?? dependency.version_requirement ?? "review"}`;
            case "review":
                return dependency.version_requirement
                    ? `Installed: ${describeInstallSource(dependency.match)}; ${dependency.version_requirement} needs review`
                    : `Installed: ${describeInstallSource(dependency.match)}; version unknown`;
            default:
                return dependency.version_requirement
                    ? `Missing from this game folder; ${dependency.version_requirement}`
                    : "Missing from this game folder";
        }
    }

    function dependencyPrimaryActionLabel(dependency: ResolvedDependency): string {
        switch (dependency.status) {
            case "missing":
                return "Install";
            case "version-mismatch":
                return "Update";
            case "review":
                return "Review";
            default:
                return "Details";
        }
    }

    function dependencyPrimaryActionTitle(dependency: ResolvedDependency): string {
        switch (dependency.status) {
            case "missing":
                return "Open this dependency in the manager so you can choose a file and hand it to Vortex.";
            case "version-mismatch":
                return "Open this dependency in the manager to review the required version.";
            case "review":
                return "Open this dependency in the manager to review version or range details.";
            default:
                return "Open this dependency in the manager.";
        }
    }

    function shouldShowDependencyFooterReviewAction(): boolean {
        return (
            totalDependencyIssueCount > 0 ||
            totalDependencyReviewCount > 0 ||
            selectedAuthorRequirements.length > 0 ||
            nestedDependencyCheckPending
        );
    }

    function dependencyFooterReviewLabel(): string {
        if (totalDependencyIssueCount > 0) {
            return "Review Dependencies";
        }

        if (authorRequirementWarningCount > 0) {
            return "Review Warnings";
        }

        if (totalDependencyReviewCount > 0 || selectedAuthorRequirements.length > 0) {
            return "Review Requirements";
        }

        if (nestedDependencyCheckPending) {
            return "Check Dependencies";
        }

        return "Review Dependencies";
    }

    function dependencyFooterReviewTitle(): string {
        if (totalDependencyIssueCount > 0) {
            return "Jump to missing or version-mismatched dependency rows before Vortex handoff.";
        }

        if (totalDependencyReviewCount > 0 || selectedAuthorRequirements.length > 0) {
            return "Jump to API, nested, or author requirement review details before Vortex handoff.";
        }

        if (nestedDependencyCheckPending) {
            return "Jump to dependency checks; nested dependency lookup is available for this file.";
        }

        return "Jump to dependency details.";
    }

    function dependencyRequirementLabel(dependency: NexusModDependency): string {
        return dependency.version ? `v${dependency.version}` : (dependency.version_requirement ?? "");
    }

    function buildInstallPlan(
        mod: NexusMod | null,
        file: NexusModFile | null,
        match: InstalledInventoryEntry | null,
        conflict: LocalConflict | null,
        dependencies: ResolvedDependency[],
        nestedDependencies: ResolvedNestedDependency[],
        authorRequirements: AuthorRequirementLink[],
        dependencyMessage: string,
        nestedCheckPending: boolean,
        nestedCheckSummary: string,
        isCheckingNestedDependencies: boolean,
        stagingPath: string | null,
        placement: InstallPlacement
    ): InstallPlan {
        if (!mod || !file) {
            return {
                action: "Choose a file",
                target: "-",
                placement: "Auto",
                tone: "blocked",
                notes: ["Select a Nexus file before handing it to Vortex."]
            };
        }

        const autoTarget = match?.expectedLocation ?? inferNexusInstallTarget(mod, file);
        const explicitTarget = installPlacementTarget(placement);
        const target = explicitTarget ?? autoTarget;
        const reviewNotes: string[] = [];
        const infoNotes: string[] = [];
        const missingCount = dependencies.filter(dependency => dependency.status === "missing").length;
        const mismatchCount = dependencies.filter(dependency => dependency.status === "version-mismatch").length;
        const reviewCount = dependencies.filter(dependency => dependency.status === "review").length;
        const nestedMissingCount = nestedDependencies.filter(source => source.dependency.status === "missing").length;
        const nestedMismatchCount = nestedDependencies.filter(
            source => source.dependency.status === "version-mismatch"
        ).length;
        const nestedReviewCount = nestedDependencies.filter(source => source.dependency.status === "review").length;
        const dependencyLookupState = installPlanDependencyLookupState(dependencyMessage);

        if (!stagingPath) {
            reviewNotes.push("Vortex deployment metadata was not detected in this game folder yet.");
        }

        if (isReviewNexusFile(file)) {
            reviewNotes.push(
                `The selected file is marked ${fileChoiceCategoryLabel(file)} and should be reviewed before Vortex handoff.`
            );
        }

        if (dependencyLookupState === "checking") {
            reviewNotes.push("Dependency lookup is still running for the selected file.");
        } else if (dependencyLookupState === "failed") {
            reviewNotes.push("Dependency lookup failed; review requirements manually before Vortex handoff.");
        } else if (dependencies.length === 0 && dependencyLookupState === "empty") {
            infoNotes.push(
                "Nexus returned no API dependency rows for this file; still review the author's directions."
            );
        }

        if (missingCount > 0) {
            reviewNotes.push(`${missingCount} dependency ${missingCount === 1 ? "is" : "are"} missing locally.`);
        }

        if (mismatchCount > 0) {
            reviewNotes.push(`${mismatchCount} dependency ${mismatchCount === 1 ? "has" : "have"} a version mismatch.`);
        }

        if (reviewCount > 0) {
            reviewNotes.push(
                `${reviewCount} installed dependency ${reviewCount === 1 ? "needs" : "need"} a version review.`
            );
        }

        if (dependencies.length > 0 && missingCount === 0 && mismatchCount === 0 && reviewCount === 0) {
            infoNotes.push(
                `${dependencies.length} API dependency ${dependencies.length === 1 ? "row looks" : "rows look"} clear locally.`
            );
        }

        if (isCheckingNestedDependencies) {
            reviewNotes.push("Nested dependency check is still running.");
        } else if (nestedCheckPending) {
            reviewNotes.push(
                nestedCheckSummary ||
                    "Nested dependency files have not been checked. Check them before handing this file to Vortex."
            );
        } else if (nestedCheckSummary) {
            infoNotes.push(nestedCheckSummary);
        }

        if (nestedMissingCount > 0) {
            reviewNotes.push(
                `${nestedMissingCount} nested dependency ${nestedMissingCount === 1 ? "is" : "are"} missing locally.`
            );
        }

        if (nestedMismatchCount > 0) {
            reviewNotes.push(
                `${nestedMismatchCount} nested dependency ${nestedMismatchCount === 1 ? "has" : "have"} a version mismatch.`
            );
        }

        if (nestedReviewCount > 0) {
            reviewNotes.push(
                `${nestedReviewCount} nested installed dependency ${nestedReviewCount === 1 ? "needs" : "need"} a version review.`
            );
        }

        if (
            nestedDependencies.length > 0 &&
            nestedMissingCount === 0 &&
            nestedMismatchCount === 0 &&
            nestedReviewCount === 0
        ) {
            infoNotes.push(
                `${nestedDependencies.length} nested dependency ${nestedDependencies.length === 1 ? "row looks" : "rows look"} clear locally.`
            );
        }

        const authorWarningCount = authorRequirements.filter(requirement => requirement.status === "warning").length;
        const authorReviewCount = authorRequirements.filter(requirement => requirement.status === "review").length;
        const authorDetectedCount = authorRequirements.filter(requirement => requirement.status === "detected").length;
        if (authorWarningCount > 0) {
            reviewNotes.push(
                `${authorWarningCount} author compatibility ${authorWarningCount === 1 ? "warning needs" : "warnings need"} review.`
            );
        }

        if (authorReviewCount > 0) {
            reviewNotes.push(
                `${authorReviewCount} author requirement ${authorReviewCount === 1 ? "needs" : "need"} manual review.`
            );
        }

        if (authorDetectedCount > 0) {
            infoNotes.push(
                `${authorDetectedCount} author runtime/library ${authorDetectedCount === 1 ? "hint was" : "hints were"} detected locally.`
            );
        }

        if (conflict) {
            reviewNotes.push(`Local conflict detected across ${conflict.entries.length} matching installs.`);
        }

        if (placement === "manual-review") {
            reviewNotes.push(
                "Manual placement review selected; confirm the author's directions before Vortex handoff."
            );
        }

        if (explicitTarget && match && match.expectedLocation !== explicitTarget) {
            reviewNotes.push(
                `Placement override differs from the detected local install target ${match.expectedLocation}.`
            );
        }

        if (match && !match.enabled) {
            reviewNotes.push("The local match is currently disabled.");
        }

        const notes = [...reviewNotes, ...infoNotes];
        return {
            action: installPlanAction(mod, match),
            target,
            placement: installPlacementLabel(placement),
            tone: reviewNotes.length > 0 ? "review" : "ready",
            notes: notes.length > 0 ? notes : ["No local blockers detected from API dependency data."]
        };
    }

    function installPlanDependencyLookupState(message: string): "checking" | "failed" | "empty" | "loaded" | "unknown" {
        const normalized = message.trim().toLowerCase();
        if (!normalized) {
            return "unknown";
        }

        if (normalized.includes("checking")) {
            return "checking";
        }

        if (normalized.includes("failed")) {
            return "failed";
        }

        if (normalized.includes("no api") || normalized.includes("returned no")) {
            return "empty";
        }

        if (normalized.includes("returned")) {
            return "loaded";
        }

        return "unknown";
    }

    function installPlanAction(mod: NexusMod, match: InstalledInventoryEntry | null): string {
        if (!match) {
            return "Install with Vortex";
        }

        if (updateVerdictForVersions(match.version, mod.version).isUpdate) {
            return "Update with Vortex";
        }

        return match.installSource === "vortex" ? "Repair/redeploy in Vortex" : "Import/update via Vortex";
    }

    function installPlacementLabel(placement: InstallPlacement): string {
        switch (placement) {
            case "bepinex-plugin":
                return "BepInEx plugin";
            case "redloader-mod":
                return "RedLoader mod";
            case "redloader-library":
                return "RedLoader library";
            case "manual-review":
                return "Manual review";
            default:
                return "Auto";
        }
    }

    function installPlacementTarget(placement: InstallPlacement): string | null {
        switch (placement) {
            case "bepinex-plugin":
                return "BepInEx/plugins";
            case "redloader-mod":
                return "Mods";
            case "redloader-library":
                return "Libs";
            case "manual-review":
                return "Manual review";
            default:
                return null;
        }
    }

    function inferNexusInstallTarget(mod: NexusMod, file: NexusModFile): string {
        const text = [mod.loader_type, mod.category_name, mod.name, file.category_name, file.name, file.description]
            .filter(Boolean)
            .join(" ")
            .toLowerCase();

        if (/\b(bepinex|plugin|plugins)\b/.test(text)) {
            return "BepInEx/plugins";
        }

        if (/\b(library|libraries|lib|libs)\b/.test(text)) {
            return "Libs";
        }

        return "Mods";
    }

    function sortNexusFilesForDisplay(files: NexusModFile[], recommendedFileId: number | null): NexusModFile[] {
        return [...files].sort(
            (a, b) =>
                nexusFileDisplayRank(a, recommendedFileId) - nexusFileDisplayRank(b, recommendedFileId) ||
                (b.uploaded_timestamp ?? 0) - (a.uploaded_timestamp ?? 0) ||
                a.name.localeCompare(b.name)
        );
    }

    function filterDisplayedNexusFiles(
        files: NexusModFile[],
        recommendedFileId: number | null,
        selectedId: number | null,
        filter: NexusFileListFilter
    ): NexusModFile[] {
        const sorted = sortNexusFilesForDisplay(files, recommendedFileId);

        switch (filter) {
            case "main":
                return sorted.filter(file => isMainNexusFileChoice(file, recommendedFileId));
            case "review":
                return sorted.filter(isReviewNexusFile);
            case "selected":
                return selectedId === null ? [] : sorted.filter(file => file.file_id === selectedId);
            default:
                return sorted;
        }
    }

    function isMainNexusFileChoice(file: NexusModFile, recommendedFileId: number | null): boolean {
        return (
            !isReviewNexusFile(file) &&
            (file.file_id === recommendedFileId || file.is_primary || normalizedNexusFileCategory(file) === "main")
        );
    }

    function describeFileListFilter(filter: NexusFileListFilter): string {
        switch (filter) {
            case "main":
                return "current main or recommended files";
            case "review":
                return "archived, old, or removed files";
            case "selected":
                return "the selected file";
            default:
                return "files";
        }
    }

    function nexusFileDisplayRank(file: NexusModFile, recommendedFileId: number | null): number {
        if (recommendedFileId !== null && file.file_id === recommendedFileId) {
            return 0;
        }

        const category = normalizedNexusFileCategory(file);
        if (file.is_primary || category === "main") {
            return 1;
        }

        if (category === "optional" || category === "miscellaneous") {
            return 2;
        }

        return isReviewNexusFile(file) ? 4 : 3;
    }

    function normalizedNexusFileCategory(file: NexusModFile): string {
        return (file.category_name ?? "unknown").trim().toLowerCase();
    }

    function isReviewNexusFile(file: NexusModFile): boolean {
        return /^(archived|old_version|removed)$/i.test(normalizedNexusFileCategory(file));
    }

    function fileChoiceCategoryLabel(file: NexusModFile): string {
        return (file.category_name ?? "file").replace(/_/g, " ");
    }

    function fileChoiceBadge(file: NexusModFile, recommendedFileId: number | null): string {
        if (recommendedFileId !== null && file.file_id === recommendedFileId) {
            return "Recommended";
        }

        if (isReviewNexusFile(file)) {
            return "Review";
        }

        const category = normalizedNexusFileCategory(file);
        if (file.is_primary) {
            return "Primary";
        }

        if (category === "main") {
            return "Main";
        }

        return "";
    }

    function describeFileChoiceReadiness(
        fileCount: number,
        recommendedCount: number,
        reviewCount: number,
        loading: boolean
    ): string {
        if (fileCount === 0) {
            return loading ? "Loading files" : "No files returned";
        }

        const parts = [`${fileCount} total`];
        if (recommendedCount > 0) {
            parts.push(`${recommendedCount} main`);
        }

        if (reviewCount > 0) {
            parts.push(`${reviewCount} review`);
        }

        return parts.join(" · ");
    }

    function describeSelectedFileReadiness(
        file: NexusModFile | null,
        recommendedFileId: number | null,
        fileCount: number
    ): string {
        if (!file) {
            return fileCount > 0 ? "Choose a file" : "No file selected";
        }

        const badge = fileChoiceBadge(file, recommendedFileId);
        const review = isReviewNexusFile(file) ? "Review" : "Ready";
        return [badge, fileChoiceCategoryLabel(file), `v${fileVersionLabel(file)}`, formatSizeKb(file.size), review]
            .filter(Boolean)
            .join(" · ");
    }

    function describeFileReviewReadiness(fileCount: number, reviewCount: number): string {
        if (fileCount === 0) {
            return "No review files";
        }

        if (reviewCount === 0) {
            return "No archived/old files";
        }

        return `${reviewCount} archived/old`;
    }

    function installPlanToneLabel(tone: InstallPlanTone): string {
        switch (tone) {
            case "ready":
                return "Ready";
            case "blocked":
                return "Blocked";
            default:
                return "Review";
        }
    }

    async function openDependencyPage(dependency: ResolvedDependency) {
        if (!dependency.mod_id) {
            return;
        }

        await shell.open(`https://www.nexusmods.com/sonsoftheforest/mods/${dependency.mod_id}`);
    }

    async function openDependencyDetails(dependency: ResolvedDependency) {
        const dependencyMod = nexusModForDependency(dependency);
        if (!dependencyMod) {
            return;
        }

        await openModDetails(dependencyMod, { pushCurrent: true });
    }

    async function openAuthorRequirement(requirement: AuthorRequirementLink) {
        if (requirement.mod_id) {
            const linkedMod = mods.find(mod => mod.mod_id === requirement.mod_id) ??
                knownNexusDetails[requirement.mod_id] ?? {
                    mod_id: requirement.mod_id,
                    name: requirement.label,
                    summary: "Requirement linked from the author's Nexus description.",
                    category_name: "Author requirement",
                    category_source: "inferred" as const,
                    loader_type: "Unknown"
                };
            await openModDetails(linkedMod, { pushCurrent: true });
            return;
        }

        if (requirement.match) {
            await openInventoryLocation(requirement.match);
            return;
        }

        if (requirement.url) {
            await openExternalTarget(requirement.url);
        }
    }

    async function openDependencyLocation(dependency: ResolvedDependency) {
        if (!dependency.match) {
            return;
        }

        await openInventoryLocation(dependency.match);
    }

    function nexusModForDependency(dependency: ResolvedDependency): NexusMod | null {
        if (!dependency.mod_id) {
            return null;
        }

        const loadedMod = mods.find(mod => mod.mod_id === dependency.mod_id);
        if (loadedMod) {
            return loadedMod;
        }

        const summary = [
            dependency.file_name,
            dependency.group_name,
            dependency.version ? `Requires ${dependency.version}` : ""
        ]
            .filter(Boolean)
            .join(" · ");

        return {
            mod_id: dependency.mod_id,
            name: dependency.mod_name,
            summary: summary || "Dependency returned by the Nexus file dependency API.",
            version: dependency.version,
            category_name: "Dependency",
            category_source: "inferred",
            loader_type: "Unknown"
        };
    }

    function findLocalConflicts(entries: InstalledInventoryEntry[]): LocalConflict[] {
        const groups = new Map<string, InstalledInventoryEntry[]>();

        for (const entry of entries) {
            for (const key of conflictCandidateKeys(entry)) {
                groups.set(key, [...(groups.get(key) ?? []), entry]);
            }
        }

        const seenGroups = new Set<string>();
        const conflicts: LocalConflict[] = [];

        for (const [key, groupedEntries] of groups) {
            const uniqueEntries = uniqueInventoryEntries(groupedEntries);
            if (uniqueEntries.length < 2) {
                continue;
            }

            const distinctInstallTargets = new Set(uniqueEntries.map(conflictInstallTarget));
            if (distinctInstallTargets.size < 2) {
                continue;
            }

            const signature = uniqueEntries.map(inventoryEntryKey).sort().join("||");
            if (seenGroups.has(signature)) {
                continue;
            }

            seenGroups.add(signature);
            conflicts.push({
                key,
                label: conflictLabel(key, uniqueEntries),
                entries: uniqueEntries
            });
        }

        return conflicts.sort((left, right) => left.label.localeCompare(right.label));
    }

    function conflictCandidateKeys(entry: InstalledInventoryEntry): string[] {
        const keys: string[] = [];
        const nexusId = numericNexusId(entry.nexusModId);
        if (nexusId) {
            keys.push(`nexus:${nexusId}`);
        }

        const nameKey = normalizeMatchKey(entry.name);
        if (nameKey.length >= 4) {
            keys.push(`name:${nameKey}`);
        }

        const idKey = normalizeMatchKey(entry.id);
        if (idKey.length >= 4 && idKey !== nameKey) {
            keys.push(`id:${idKey}`);
        }

        const packageKey = normalizeMatchKey(entry.vortexPackage);
        if (packageKey.length >= 4 && packageKey !== nameKey && packageKey !== idKey) {
            keys.push(`package:${packageKey}`);
        }

        return keys;
    }

    function uniqueInventoryEntries(entries: InstalledInventoryEntry[]): InstalledInventoryEntry[] {
        const seen = new Set<string>();
        return entries.filter(entry => {
            const key = inventoryEntryKey(entry);
            if (seen.has(key)) {
                return false;
            }

            seen.add(key);
            return true;
        });
    }

    function inventoryEntryKey(entry: InstalledInventoryEntry): string {
        return [
            entry.installSource,
            entry.expectedLocation,
            entry.nexusModId ?? "",
            entry.packagePath ?? "",
            entry.assemblyPath ?? "",
            entry.vortexPackage ?? "",
            entry.id,
            entry.name
        ].join("|");
    }

    function conflictInstallTarget(entry: InstalledInventoryEntry): string {
        return [
            entry.installSource,
            entry.expectedLocation,
            entry.packagePath ?? entry.assemblyPath ?? entry.vortexPackage ?? entry.id
        ].join("|");
    }

    function conflictLabel(key: string, entries: InstalledInventoryEntry[]): string {
        const displayName =
            entries
                .map(entry => entry.name)
                .sort((left, right) => left.length - right.length || left.localeCompare(right))[0] ?? "Duplicate mod";

        if (key.startsWith("nexus:")) {
            return `${displayName} (${key.replace("nexus:", "Nexus #")})`;
        }

        return displayName;
    }

    function conflictGroupSummary(conflict: LocalConflict): string {
        const sources = Array.from(new Set(conflict.entries.map(describeInstallSource))).join(" / ");
        const locations = Array.from(new Set(conflict.entries.map(entry => entry.expectedLocation))).join(" / ");
        return `${conflict.entries.length} installs · ${sources} · ${locations}`;
    }

    function conflictEntryPath(entry: InstalledInventoryEntry): string {
        return entry.packagePath ?? entry.assemblyPath ?? entry.vortexPackage ?? entry.id;
    }

    function conflictEntryActionLabel(entry: InstalledInventoryEntry): string {
        if (activeConflictEntryKey === inventoryEntryKey(entry)) {
            return "Saving...";
        }

        if (entry.installSource === "vortex") {
            return "Use Vortex";
        }

        return entry.enabled ? "Disable" : "Enable";
    }

    function isConflictedEntry(entry: InstalledInventoryEntry | null | undefined): boolean {
        return !!entry && localConflictEntryKeys.has(inventoryEntryKey(entry));
    }

    function conflictForEntry(entry: InstalledInventoryEntry | null | undefined): LocalConflict | null {
        if (!entry) {
            return null;
        }

        const key = inventoryEntryKey(entry);
        return (
            localConflicts.find(conflict =>
                conflict.entries.some(conflictEntry => inventoryEntryKey(conflictEntry) === key)
            ) ?? null
        );
    }

    function hasNexusUpdate(mod: NexusMod): boolean {
        return nexusUpdateLabel(mod) === "Update available";
    }

    function hasInventoryUpdate(entry: InstalledInventoryEntry): boolean {
        return inventoryUpdateLabel(entry) === "Update available";
    }

    function nexusNeedsAttention(mod: NexusMod): boolean {
        const match = installedMatch(mod);
        return (
            hasNexusUpdate(mod) ||
            isConflictedEntry(match) ||
            (!!match && !match.enabled) ||
            (!match && isNexusModTracked(mod.mod_id))
        );
    }

    function inventoryNeedsAttention(entry: InstalledInventoryEntry): boolean {
        return hasInventoryUpdate(entry) || isConflictedEntry(entry) || !entry.enabled;
    }

    function inventoryEntryNeedsEndorsement(entry: InstalledInventoryEntry): boolean {
        if (!endorsementsLoaded) {
            return false;
        }

        const modId = numericNexusId(entry.nexusModId);
        return !!modId && !isNexusModEndorsed(modId);
    }

    function nexusModNeedsEndorsement(mod: NexusMod): boolean {
        const match = installedMatch(mod);
        return !!match && inventoryEntryNeedsEndorsement(match);
    }

    function inventoryHasNexusModId(modId: number | string | null | undefined): boolean {
        const normalizedModId = numericNexusId(modId);
        return !!normalizedModId && inventory.some(entry => numericNexusId(entry.nexusModId) === normalizedModId);
    }

    function sortNexusMods(items: NexusMod[]): NexusMod[] {
        return [...items].sort((left, right) => {
            switch (selectedNexusSort) {
                case "updated":
                    return (
                        compareNumbers(modUpdatedValue(right), modUpdatedValue(left)) ||
                        compareText(left.name, right.name)
                    );
                case "downloads":
                    return (
                        compareNumbers(right.mod_downloads, left.mod_downloads) || compareText(left.name, right.name)
                    );
                case "endorsements":
                    return (
                        compareNumbers(right.endorsement_count, left.endorsement_count) ||
                        compareText(left.name, right.name)
                    );
                case "name":
                    return compareText(left.name, right.name);
                case "version":
                    return compareText(left.version ?? "", right.version ?? "") || compareText(left.name, right.name);
                default:
                    return (
                        compareNumbers(nexusAttentionRank(left), nexusAttentionRank(right)) ||
                        compareNumbers(modUpdatedValue(right), modUpdatedValue(left)) ||
                        compareText(left.name, right.name)
                    );
            }
        });
    }

    function sortInstalledEntries(items: InstalledInventoryEntry[]): InstalledInventoryEntry[] {
        return [...items].sort((left, right) => {
            switch (selectedInstalledSort) {
                case "name":
                    return compareText(left.name, right.name);
                case "source":
                    return compareText(left.installSource, right.installSource) || compareText(left.name, right.name);
                case "location":
                    return (
                        compareText(left.expectedLocation, right.expectedLocation) || compareText(left.name, right.name)
                    );
                case "state":
                    return (
                        compareNumbers(Number(right.enabled), Number(left.enabled)) ||
                        compareText(left.name, right.name)
                    );
                case "version":
                    return compareText(left.version ?? "", right.version ?? "") || compareText(left.name, right.name);
                default:
                    return (
                        compareNumbers(installedAttentionRank(left), installedAttentionRank(right)) ||
                        compareText(left.name, right.name)
                    );
            }
        });
    }

    function nexusAttentionRank(mod: NexusMod): number {
        const match = installedMatch(mod);
        if (isConflictedEntry(match)) {
            return 0;
        }

        if (hasNexusUpdate(mod)) {
            return 1;
        }

        if (match && !match.enabled) {
            return 2;
        }

        if (!match && isNexusModTracked(mod.mod_id)) {
            return 3;
        }

        return match ? 4 : 5;
    }

    function installedAttentionRank(entry: InstalledInventoryEntry): number {
        if (isConflictedEntry(entry)) {
            return 0;
        }

        if (hasInventoryUpdate(entry)) {
            return 1;
        }

        if (!entry.enabled) {
            return 2;
        }

        return 3;
    }

    function modUpdatedValue(mod: NexusMod): number {
        if (mod.updated_timestamp) {
            return mod.updated_timestamp;
        }

        const parsed = mod.updated_time ? Date.parse(mod.updated_time) : Number.NaN;
        return Number.isFinite(parsed) ? parsed / 1000 : 0;
    }

    function compareText(left: string, right: string): number {
        return left.localeCompare(right, undefined, { numeric: true, sensitivity: "base" });
    }

    function compareNumbers(left: number | undefined, right: number | undefined): number {
        return (left ?? 0) - (right ?? 0);
    }

    function buildNexusCategoryOptions(categories: NexusCategory[], loadedMods: NexusMod[]): string[] {
        const ordered = categories
            .map(category => category.name)
            .filter(
                (name, index, names) =>
                    name &&
                    names.findIndex(candidate => nexusCategoryKey(candidate) === nexusCategoryKey(name)) === index
            );
        const orderedNames = new Set(ordered.map(name => nexusCategoryKey(name)));
        const extra = Array.from(
            new Set(
                loadedMods
                    .map(mod => mod.category_name)
                    .filter((name): name is string => !!name && !orderedNames.has(nexusCategoryKey(name)))
            )
        ).sort((left, right) => left.localeCompare(right));

        return [...ordered, ...extra];
    }

    function buildNexusCategoryFilterOptions(): FilterCountOption[] {
        const baseMods = mods.filter(mod => {
            const match = installedMatch(mod);
            return (
                matchesNexusSearch(mod) &&
                nexusModMatchesInstallFilter(mod, match, selectedInstallFilter) &&
                nexusModMatchesTypeFilterValue(mod, match, selectedModTypeFilter)
            );
        });

        return [
            {
                count: baseMods.length,
                label: filterCountLabel(
                    catalogMode === "installed" ? "All categories (online)" : "All categories",
                    baseMods.length
                ),
                value: "all"
            },
            ...nexusCategoryOptions.map(category => {
                const count = baseMods.filter(mod => nexusModMatchesCategoryFilter(mod, category)).length;
                return {
                    count,
                    label: filterCountLabel(category, count),
                    value: category
                };
            })
        ];
    }

    function buildInstallFilterOptions(): FilterCountOption<InstallFilter>[] {
        if (catalogMode === "installed") {
            const baseEntries = inventory.filter(
                entry =>
                    matchesInstalledSearch(entry) && installedEntryMatchesTypeFilterValue(entry, selectedModTypeFilter)
            );
            return INSTALL_FILTERS.map(filter => {
                const count = baseEntries.filter(entry => installedEntryMatchesInstallFilter(entry, filter)).length;
                return {
                    count,
                    label: filterCountLabel(installFilterLabel(filter), count),
                    value: filter
                };
            });
        }

        const baseMods = mods.filter(mod => {
            const match = installedMatch(mod);
            return (
                matchesNexusSearch(mod) &&
                nexusModMatchesCategoryFilter(mod, selectedNexusCategory) &&
                nexusModMatchesTypeFilterValue(mod, match, selectedModTypeFilter)
            );
        });

        return INSTALL_FILTERS.map(filter => {
            const count = baseMods.filter(mod => nexusModMatchesInstallFilter(mod, installedMatch(mod), filter)).length;
            return {
                count,
                label: filterCountLabel(installFilterLabel(filter), count),
                value: filter
            };
        });
    }

    function buildModTypeFilterOptions(): FilterCountOption<ModTypeFilter>[] {
        if (catalogMode === "installed") {
            const baseEntries = inventory.filter(
                entry =>
                    matchesInstalledSearch(entry) && installedEntryMatchesInstallFilter(entry, selectedInstallFilter)
            );
            return MOD_TYPE_FILTERS.map(filter => {
                const count = baseEntries.filter(entry => installedEntryMatchesTypeFilterValue(entry, filter)).length;
                return {
                    count,
                    label: filterCountLabel(modTypeFilterLabel(filter), count),
                    value: filter
                };
            });
        }

        const baseMods = mods.filter(mod => {
            const match = installedMatch(mod);
            return (
                matchesNexusSearch(mod) &&
                nexusModMatchesCategoryFilter(mod, selectedNexusCategory) &&
                nexusModMatchesInstallFilter(mod, match, selectedInstallFilter)
            );
        });

        return MOD_TYPE_FILTERS.map(filter => {
            const count = baseMods.filter(mod =>
                nexusModMatchesTypeFilterValue(mod, installedMatch(mod), filter)
            ).length;
            return {
                count,
                label: filterCountLabel(modTypeFilterLabel(filter), count),
                value: filter
            };
        });
    }

    function filterCountLabel(label: string, count: number): string {
        return `${label} (${count})`;
    }

    function installFilterLabel(filter: InstallFilter): string {
        switch (filter) {
            case "attention":
                return "Needs attention";
            case "installed":
                return "Installed";
            case "missing":
                return "Not installed";
            case "updates":
                return "Updates";
            case "disabled":
                return "Disabled";
            case "vortex":
                return "Vortex";
            case "native":
                return "Modstoke";
            case "manual":
                return "Manual";
            case "tracked":
                return "Tracked";
            case "endorsements":
                return "Needs endorsement";
            case "conflicts":
                return "Conflicts";
            default:
                return "All installs";
        }
    }

    function modTypeFilterLabel(filter: ModTypeFilter): string {
        switch (filter) {
            case "bepinex-plugin":
                return "BepInEx plugins";
            case "redloader-mod":
                return "RedLoader mods";
            case "redloader-library":
                return "RedLoader libraries";
            case "vortex":
                return "Vortex / Nexus";
            case "native":
                return "Modstoke";
            case "manual":
                return "Manual / local";
            default:
                return "All mod types";
        }
    }

    function nexusSortLabel(sort: NexusSortMode): string {
        switch (sort) {
            case "updated":
                return "Updated";
            case "downloads":
                return "Downloads";
            case "endorsements":
                return "Endorsements";
            case "name":
                return "Name";
            case "version":
                return "Version";
            default:
                return "Attention";
        }
    }

    function installedSortLabel(sort: InstalledSortMode): string {
        switch (sort) {
            case "name":
                return "Name";
            case "source":
                return "Source";
            case "location":
                return "Location";
            case "state":
                return "State";
            case "version":
                return "Version";
            default:
                return "Attention";
        }
    }

    function buildNexusEmptyState(): { title: string; detail: string; chips: string[] } {
        const isOnline = catalogMode === "online";
        const loadedCount = isOnline ? mods.length : inventory.length;
        const visibleCount = isOnline ? visibleNexusMods.length : visibleInstalledEntries.length;
        const modeLabel = isOnline ? "Online Nexus" : "Installed inventory";
        const chips = buildNexusEmptyChips();

        if (visibleCount > 0) {
            return { title: "", detail: "", chips };
        }

        if (isOnline && catalogError && loadedCount === 0) {
            return {
                title: "Nexus catalog unavailable",
                detail: `The ${viewLabel(selectedView)} feed could not be loaded. Retry above or choose another feed.`,
                chips
            };
        }

        if (hasActiveNexusFilters && loadedCount > 0) {
            return {
                title: isOnline ? "No Nexus mods match these filters" : "No installed mods match these filters",
                detail: `${formatCount(loadedCount)} ${isOnline ? "catalog" : "installed"} ${loadedCount === 1 ? "row is" : "rows are"} loaded, but the active filters hide every result. Clear filters or adjust the chips below.`,
                chips
            };
        }

        if (!isOnline) {
            return {
                title: "No installed mods detected",
                detail: "Refresh inventory after installing with Vortex, the native store, or a manual local package.",
                chips
            };
        }

        return {
            title: "No Nexus catalog rows loaded",
            detail:
                selectedView === "all"
                    ? "The official Nexus catalog sync and local cache do not have visible Sons Of The Forest rows yet. Refresh the catalog after connecting Nexus, or choose a narrower feed."
                    : `The ${viewLabel(selectedView)} feed for ${modeLabel} did not return visible rows yet. Refresh the catalog or choose another feed.`,
            chips
        };
    }

    function nexusSummaryNote(): string {
        const attentionCount = catalogMode === "online" ? onlineAttentionCount : installedAttentionCount;
        if (attentionCount > 0) {
            return `${attentionCount} need attention`;
        }

        if (selectedInstallFilter !== "all" || selectedModTypeFilter !== "all") {
            return "Source filters active";
        }

        if (catalogMode === "online" && selectedNexusCategory !== "all") {
            return "Category filter active";
        }

        if (nexusSearchTerm.trim().length > 0) {
            return embeddedStorePreview ? "Shared search" : "Search active";
        }

        if (catalogMode === "installed") {
            return `${vortexCount} Vortex / ${nativeCount} native / ${manualCount} manual`;
        }

        if (trackedModsLoaded && trackedCount > 0) {
            return `${trackedCount} tracked`;
        }

        return catalogMode === "online" ? "Known Nexus catalog" : "Cached Nexus feed";
    }

    function nexusCatalogCacheSummary(): string {
        const parts = [
            `Official metadata cached for ${NEXUS_CACHE_TTL_MINUTES} minutes. Account snapshots expire after 24 hours; use Refresh to sync.`
        ];

        if (nexusLocalCatalogCount > 0) {
            parts.push(`${formatCount(nexusLocalCatalogCount)} saved for this account.`);
        }

        if (nexusLatestApiRowCount > 0) {
            parts.push(`${formatCount(nexusLatestApiRowCount)} refreshed from Nexus.`);
        }

        if (nexusCatalogUsedLocalFallback) {
            parts.push("Using local catalog fallback.");
        }

        if (nexusCatalogLoadedAt) {
            parts.push(formatCatalogLoadedAt(nexusCatalogLoadedAt));
        } else if (nexusLocalCatalogLoadedAt) {
            parts.push(
                `Remembered ${new Date(nexusLocalCatalogLoadedAt).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}.`
            );
        }

        return parts.join(" ");
    }

    function buildNexusEmptyChips(): string[] {
        const chips: string[] = [catalogMode === "online" ? "Mode: Online Nexus" : "Mode: Installed inventory"];

        if (catalogMode === "online") {
            chips.push(`Feed: ${viewLabel(selectedView)}`);
        }

        const search = nexusSearchTerm.trim();
        if (search) {
            chips.push(`Search: ${truncateChipValue(search)}`);
        }

        if (catalogMode === "online" && selectedNexusCategory !== "all") {
            chips.push(`Category: ${selectedNexusCategory}`);
        }

        if (selectedInstallFilter !== "all") {
            chips.push(`Install: ${installFilterLabel(selectedInstallFilter)}`);
        }

        if (selectedModTypeFilter !== "all") {
            chips.push(`Type: ${modTypeFilterLabel(selectedModTypeFilter)}`);
        }

        chips.push(
            catalogMode === "online"
                ? `Sort: ${nexusSortLabel(selectedNexusSort)}`
                : `Sort: ${installedSortLabel(selectedInstalledSort)}`
        );

        return chips;
    }

    function truncateChipValue(value: string): string {
        return value.length > 36 ? `${value.slice(0, 33)}...` : value;
    }

    function nexusCategoryKey(category: string | undefined): string {
        return (category ?? "").trim().replace(/\s+/g, " ").toLowerCase();
    }

    function nexusCategorySourceBadge(source: NexusCategorySource | undefined): string | null {
        switch (source) {
            case "local":
                return "taxonomy";
            case "inferred":
                return "inferred";
            default:
                return null;
        }
    }

    function nexusCategorySourceTitle(mod: NexusMod | null | undefined): string {
        const category = mod?.category_name ?? "Nexus";
        switch (mod?.category_source) {
            case "api":
                return `${category} category from Nexus game metadata.`;
            case "local":
                return `${category} category from the local Sons Of The Forest taxonomy cache.`;
            case "inferred":
                return `${category} category inferred from API-provided mod text because the feed omitted category data.`;
            default:
                return `${category} category.`;
        }
    }

    function matchesNexusSearch(mod: NexusMod): boolean {
        const search = nexusSearchTerm.trim().toLowerCase();

        return (
            !search ||
            [mod.name, mod.summary ?? "", mod.author ?? "", mod.uploaded_by ?? ""].some(value =>
                value.toLowerCase().includes(search)
            )
        );
    }

    function matchesInstalledSearch(entry: InstalledInventoryEntry): boolean {
        const search = nexusSearchTerm.trim().toLowerCase();

        return (
            !search ||
            [
                entry.name,
                entry.author ?? "",
                entry.version ?? "",
                entry.vortexPackage ?? "",
                entry.expectedLocation,
                entry.loaderType,
                loaderTypeLabel(entry),
                describeInstallSource(entry)
            ].some(value => value.toLowerCase().includes(search))
        );
    }

    function matchesNexusFilters(mod: NexusMod): boolean {
        const match = installedMatch(mod);
        return (
            matchesNexusSearch(mod) &&
            nexusModMatchesCategoryFilter(mod, selectedNexusCategory) &&
            nexusModMatchesTypeFilterValue(mod, match, selectedModTypeFilter) &&
            nexusModMatchesInstallFilter(mod, match, selectedInstallFilter)
        );
    }

    function nexusModMatchesCategoryFilter(mod: NexusMod, category: string): boolean {
        return category === "all" || nexusCategoryKey(mod.category_name) === nexusCategoryKey(category);
    }

    function nexusModMatchesInstallFilter(
        mod: NexusMod,
        match: InstalledInventoryEntry | null,
        filter: InstallFilter
    ): boolean {
        if (filter === "installed" && !match) {
            return false;
        }

        if (filter === "missing" && match) {
            return false;
        }

        if (filter === "updates" && !hasNexusUpdate(mod)) {
            return false;
        }

        if (filter === "disabled" && (!match || match.enabled)) {
            return false;
        }

        if (filter === "vortex" && match?.installSource !== "vortex") {
            return false;
        }

        if (filter === "native" && match?.installSource !== "native") {
            return false;
        }

        if (filter === "manual" && match?.installSource !== "manual") {
            return false;
        }

        if (filter === "tracked" && !isNexusModTracked(mod.mod_id)) {
            return false;
        }

        if (filter === "endorsements" && !nexusModNeedsEndorsement(mod)) {
            return false;
        }

        if (filter === "conflicts" && !isConflictedEntry(match)) {
            return false;
        }

        if (filter === "attention" && !nexusNeedsAttention(mod)) {
            return false;
        }

        return true;
    }

    function matchesInstalledFilters(entry: InstalledInventoryEntry): boolean {
        return (
            matchesInstalledSearch(entry) &&
            installedEntryMatchesTypeFilterValue(entry, selectedModTypeFilter) &&
            installedEntryMatchesInstallFilter(entry, selectedInstallFilter)
        );
    }

    function installedEntryMatchesInstallFilter(entry: InstalledInventoryEntry, filter: InstallFilter): boolean {
        if (filter === "vortex" && entry.installSource !== "vortex") {
            return false;
        }

        if (filter === "native" && entry.installSource !== "native") {
            return false;
        }

        if (filter === "manual" && entry.installSource !== "manual") {
            return false;
        }

        if (filter === "updates" && !hasInventoryUpdate(entry)) {
            return false;
        }

        if (filter === "disabled" && entry.enabled) {
            return false;
        }

        if (filter === "missing") {
            return false;
        }

        if (filter === "tracked" && !isNexusModTracked(entry.nexusModId)) {
            return false;
        }

        if (filter === "endorsements" && !inventoryEntryNeedsEndorsement(entry)) {
            return false;
        }

        if (filter === "conflicts" && !isConflictedEntry(entry)) {
            return false;
        }

        if (filter === "attention" && !inventoryNeedsAttention(entry)) {
            return false;
        }

        return true;
    }

    function nexusModMatchesTypeFilterValue(
        mod: NexusMod,
        match: InstalledInventoryEntry | null,
        filter: ModTypeFilter
    ): boolean {
        if (filter === "all") {
            return true;
        }

        if (filter === "vortex" || filter === "native" || filter === "manual") {
            return match?.installSource === filter;
        }

        if (match) {
            return match.loaderType === filter;
        }

        const text = [mod.loader_type, mod.category_name, mod.name, mod.summary, mod.description]
            .filter(Boolean)
            .join(" ")
            .toLowerCase();

        switch (filter) {
            case "bepinex-plugin":
                return /\b(bepinex|plugin|plugins)\b/.test(text);
            case "redloader-library":
                return /\b(redloader|red loader)\b/.test(text) && /\b(library|libraries|lib|libs)\b/.test(text);
            case "redloader-mod":
                return /\b(redloader|red loader)\b/.test(text) && !/\b(library|libraries|lib|libs)\b/.test(text);
            default:
                return true;
        }
    }

    function installedEntryMatchesTypeFilterValue(entry: InstalledInventoryEntry, filter: ModTypeFilter): boolean {
        switch (filter) {
            case "all":
                return true;
            case "vortex":
            case "native":
            case "manual":
                return entry.installSource === filter;
            default:
                return entry.loaderType === filter;
        }
    }

    function loaderTypeLabel(entry: InstalledInventoryEntry): string {
        switch (entry.loaderType) {
            case "bepinex-plugin":
                return "BepInEx plugin";
            case "redloader-library":
                return "RedLoader library";
            default:
                return "RedLoader mod";
        }
    }

    function nexusMembershipLabel(): string {
        if (session.user?.is_premium) {
            return session.user.membership_tier ? `Premium ${titleCase(session.user.membership_tier)}` : "Premium";
        }

        if (session.user?.is_supporter) {
            return session.user.membership_tier ? `Supporter ${titleCase(session.user.membership_tier)}` : "Supporter";
        }

        if (session.user?.membership_tier) {
            return titleCase(session.user.membership_tier);
        }

        return session.user?.name ? "Member" : "Nexus user";
    }

    function nexusMembershipNote(): string {
        if (session.user?.is_premium) {
            return "Premium status returned by Nexus.";
        }

        if (session.user?.is_supporter) {
            return "Supporter status detected.";
        }

        if (session.user?.membership_tier) {
            return "Nexus membership tier returned by the API.";
        }

        return "Standard Nexus account.";
    }

    function nexusMembershipBenefitNote(): string {
        if (session.user?.is_premium) {
            return "Premium detected · Nexus/Vortex handles downloads";
        }

        if (session.user?.is_supporter) {
            return "Supporter detected · downloads stay on Nexus/Vortex";
        }

        if (session.user?.membership_tier) {
            return "Tier returned · account actions stay user-controlled";
        }

        return "Local token · cached requests";
    }

    function nexusMembershipBenefitTitle(): string {
        const parts = [
            nexusMembershipNote(),
            "Download entitlement, speed, and queue behavior remain handled by Nexus and Vortex.",
            "The manager does not scrape, rehost, or bypass Nexus-hosted files.",
            "Tokens stay local and requests are cached."
        ];

        return parts.join(" ");
    }

    function titleCase(value: string): string {
        return value
            .replace(/[_-]+/g, " ")
            .replace(/\s+/g, " ")
            .trim()
            .replace(/\b\w/g, letter => letter.toUpperCase());
    }

    function vortexActionLabel(mod: NexusMod): string {
        const match = installedMatch(mod);
        if (!match) {
            return "Install with Vortex";
        }

        if (match.installSource === "vortex") {
            return nexusUpdateVerdict(mod, match).isUpdate ? "Update in Vortex" : "Reinstall in Vortex";
        }

        return "Get Vortex File";
    }

    function nexusUpdateVerdict(
        mod: NexusMod,
        match: InstalledInventoryEntry | null = installedMatch(mod)
    ): UpdateVerdict {
        if (!match) {
            return isNexusModTracked(mod.mod_id)
                ? {
                      label: "Tracked",
                      tone: "tracked",
                      isUpdate: false,
                      needsReview: false,
                      reason: "Tracked on Nexus but not installed in this game folder."
                  }
                : {
                      label: "Not installed",
                      tone: "neutral",
                      isUpdate: false,
                      needsReview: false,
                      reason: "No matching local install was detected."
                  };
        }

        return updateVerdictForVersions(match.version, mod.version);
    }

    function nexusUpdateLabel(mod: NexusMod): string {
        return nexusUpdateVerdict(mod).label;
    }

    function selectedModUpdateLabel(): string {
        return selectedMod ? selectedModUpdateVerdict().label : "-";
    }

    function selectedModUpdateTone(): UpdateTone {
        return selectedModUpdateVerdict().tone;
    }

    function selectedModUpdateReason(): string {
        return selectedModUpdateVerdict().reason;
    }

    function selectedModUpdateVerdict(): UpdateVerdict {
        return selectedMod
            ? nexusUpdateVerdict(selectedModDetails ?? selectedMod)
            : {
                  label: "-",
                  tone: "neutral",
                  isUpdate: false,
                  needsReview: false,
                  reason: "No Nexus mod is selected."
              };
    }

    function inventoryUpdateVerdict(entry: InstalledInventoryEntry): UpdateVerdict {
        const onlineMod = findOnlineModForEntry(entry);
        if (!onlineMod) {
            return entry.installSource === "vortex"
                ? {
                      label: "Refresh Nexus",
                      tone: "review",
                      isUpdate: false,
                      needsReview: true,
                      reason: "This Vortex-managed install has no loaded Nexus catalog match yet."
                  }
                : {
                      label: "Local only",
                      tone: "neutral",
                      isUpdate: false,
                      needsReview: false,
                      reason: "No Nexus catalog match was found for this local package."
                  };
        }

        return updateVerdictForVersions(entry.version, onlineMod.version);
    }

    function inventoryUpdateLabel(entry: InstalledInventoryEntry): string {
        return inventoryUpdateVerdict(entry).label;
    }

    function findOnlineModForEntry(entry: InstalledInventoryEntry): NexusMod | null {
        const entryNexusId = numericNexusId(entry.nexusModId);
        if (entryNexusId) {
            return knownNexusDetails[entryNexusId] ?? mods.find(mod => mod.mod_id === entryNexusId) ?? null;
        }

        return mods.find(mod => findMatchingInstall([entry], mod.name, mod.mod_id) !== null) ?? null;
    }

    function nexusModForInstalledEntry(entry: InstalledInventoryEntry): NexusMod | null {
        const modId = numericNexusId(entry.nexusModId);
        if (!modId) {
            return null;
        }

        return (
            findOnlineModForEntry(entry) ?? {
                mod_id: modId,
                name: entry.name,
                version: entry.version,
                author: entry.author,
                category_name: "Installed",
                loader_type: loaderTypeLabel(entry),
                summary: `${describeInstallSource(entry)} package detected in ${entry.expectedLocation}.`
            }
        );
    }

    function versionsDiffer(left?: string, right?: string): boolean {
        const comparison = compareVersionValues(left, right);
        return comparison !== "same" && comparison !== "unknown";
    }

    function updateVerdictForVersions(localVersion?: string, nexusVersion?: string): UpdateVerdict {
        const comparison = compareVersionValues(localVersion, nexusVersion);

        switch (comparison) {
            case "remote-newer":
                return {
                    label: "Update available",
                    tone: "update",
                    isUpdate: true,
                    needsReview: false,
                    reason: `Nexus version ${nexusVersion} is newer than local ${localVersion}.`
                };
            case "local-newer":
                return {
                    label: "Local newer",
                    tone: "current",
                    isUpdate: false,
                    needsReview: true,
                    reason: `Local version ${localVersion} appears newer than Nexus ${nexusVersion}.`
                };
            case "different":
                return {
                    label: "Review version",
                    tone: "review",
                    isUpdate: false,
                    needsReview: true,
                    reason: `Local version ${localVersion ?? "-"} differs from Nexus ${nexusVersion ?? "-"} but could not be ordered safely.`
                };
            case "same":
                return {
                    label: "Current",
                    tone: "current",
                    isUpdate: false,
                    needsReview: false,
                    reason: `Local version ${localVersion} matches Nexus ${nexusVersion}.`
                };
            default:
                if (nexusVersion && !localVersion) {
                    return {
                        label: "Review version",
                        tone: "review",
                        isUpdate: false,
                        needsReview: true,
                        reason: `Nexus reports ${nexusVersion}, but the local install does not expose a comparable version.`
                    };
                }

                return {
                    label: "Installed",
                    tone: "neutral",
                    isUpdate: false,
                    needsReview: false,
                    reason: localVersion
                        ? "Nexus did not return a comparable version for this match."
                        : "Neither local inventory nor Nexus exposed a comparable version."
                };
        }
    }

    function compareVersionValues(localVersion?: string, nexusVersion?: string): VersionComparison {
        const local = normalizedSemver(localVersion);
        const remote = normalizedSemver(nexusVersion);

        if (local && remote) {
            if (semver.eq(local, remote)) {
                return "same";
            }

            if (semver.gt(remote, local)) {
                return "remote-newer";
            }

            if (semver.lt(remote, local)) {
                return "local-newer";
            }
        }

        const localToken = normalizedVersionToken(localVersion);
        const remoteToken = normalizedVersionToken(nexusVersion);
        if (!localToken || !remoteToken) {
            return "unknown";
        }

        return localToken === remoteToken ? "same" : "different";
    }

    function normalizedSemver(value?: string): string | null {
        const raw = value?.trim();
        if (!raw) {
            return null;
        }

        const cleaned = raw
            .replace(/^[vV]\s*/, "")
            .replace(/[_\s]+/g, "-")
            .replace(/[^0-9A-Za-z.+-]/g, "");
        const valid = semver.valid(cleaned);
        if (valid) {
            return valid;
        }

        return semver.coerce(cleaned)?.version ?? null;
    }

    function normalizedVersionToken(value?: string): string | null {
        const normalized = value
            ?.trim()
            .toLowerCase()
            .replace(/^[vV]\s*/, "")
            .replace(/[_\s]+/g, "")
            .replace(/[^a-z0-9.+-]/g, "");

        return normalized || null;
    }

    function viewLabel(view: NexusView): string {
        switch (view) {
            case "all":
                return "All";
            case "latest_added":
                return "Latest";
            case "latest_updated":
                return "Updated";
            default:
                return "Trending";
        }
    }

    function formatTimestamp(value?: number, fallback?: string): string {
        if (value) {
            return new Date(value * 1000).toLocaleDateString();
        }

        return fallback ? new Date(fallback).toLocaleDateString() : "-";
    }

    function formatCatalogLoadedAt(value: number | null): string {
        if (!value) {
            return "Not loaded";
        }

        return `Loaded ${new Date(value).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" })}`;
    }

    function rateLimitLabel(remaining?: string, limit?: string): string {
        return `${remaining ?? "-"} / ${limit ?? "-"}`;
    }

    function rateLimitStyle(remaining?: string, limit?: string): string {
        return `--rate-percent: ${rateLimitPercent(remaining, limit)}%`;
    }

    function rateLimitPercent(remaining?: string, limit?: string): number {
        const remainingValue = Number(remaining);
        const limitValue = Number(limit);
        if (!Number.isFinite(remainingValue) || !Number.isFinite(limitValue) || limitValue <= 0) {
            return 0;
        }

        return Math.max(0, Math.min(100, Math.round((remainingValue / limitValue) * 100)));
    }

    function isRateLimitLow(remaining?: string, limit?: string): boolean {
        return rateLimitPercent(remaining, limit) > 0 && rateLimitPercent(remaining, limit) <= 10;
    }

    function isRateLimitWarning(remaining?: string, limit?: string): boolean {
        const percent = rateLimitPercent(remaining, limit);
        return percent > 10 && percent <= 25;
    }

    function formatSizeKb(value?: number): string {
        if (!value) {
            return "-";
        }

        if (value > 1024 * 1024) {
            return `${(value / 1024 / 1024).toFixed(1)} GB`;
        }

        if (value > 1024) {
            return `${(value / 1024).toFixed(1)} MB`;
        }

        return `${Math.round(value)} KB`;
    }
</script>

<div
    class="column nexus-page"
    class:nexus-catalog-tight={nexusCatalogTight}
    class:nexus-catalog-very-tight={nexusCatalogVeryTight}
    class:nexus-embedded-store-preview={embeddedStorePreview}
    class:nexus-embedded-controls-expanded={embeddedStorePreview && embeddedControlsExpanded}
    class:nexus-session-connected={session.is_connected}
    bind:this={nexusPageElement}
>
    <section class="account-panel">
        <div class="account-copy">
            <span class="panel-title nexus-heading"><LucideCompass aria-hidden="true" /> Nexus Mods</span>
            {#if session.is_connected}
                <span class="panel-subtitle">
                    Connected as {session.user?.name ?? "Nexus user"} · {nexusMembershipLabel()}
                </span>
                <span class="panel-subtitle">Signed in with Nexus Mods · Catalog requests use this account.</span>
            {:else}
                <span class="panel-subtitle">Discover Sons Of The Forest mods and manage your Vortex deployments.</span>
                <span class="panel-subtitle">
                    Public Nexus website results without sign-in do not apply your blocked categories or authors.
                </span>
            {/if}
        </div>

        {#if session.is_connected}
            <details class="account-menu">
                <summary>
                    <LucideUserRound aria-hidden="true" /> Account & deployment <LucideChevronDown aria-hidden="true" />
                </summary>
                <div class="account-menu-content">
                    <div class="account-actions">
                        <button on:click={openNexusGame}>Open Nexus</button>
                        {#if vortexStagingPath}
                            <button on:click={openVortexStaging}>Open Vortex Staging</button>
                        {/if}
                        <button
                            class="inventory-refresh-btn"
                            disabled={isRefreshingInventory}
                            title="Rescan local and Vortex-managed mod inventory"
                            on:click={refreshLocalInventoryFromUi}
                        >
                            {isRefreshingInventory ? "Scanning..." : "Refresh Inventory"}
                        </button>
                        <button class="uninstall" disabled={isDisconnecting} on:click={disconnect}>
                            {isDisconnecting ? "Disconnecting..." : "Disconnect"}
                        </button>
                    </div>
                    {#if session.rate_limit}
                        <div class="rate-row">
                            <div
                                class="rate-meter"
                                class:rate-meter-warning={isRateLimitWarning(
                                    session.rate_limit.hourly_remaining,
                                    session.rate_limit.hourly_limit
                                )}
                                class:rate-meter-low={isRateLimitLow(
                                    session.rate_limit.hourly_remaining,
                                    session.rate_limit.hourly_limit
                                )}
                                style={rateLimitStyle(
                                    session.rate_limit.hourly_remaining,
                                    session.rate_limit.hourly_limit
                                )}
                            >
                                <span>
                                    <b>Hourly</b>
                                    {rateLimitLabel(
                                        session.rate_limit.hourly_remaining,
                                        session.rate_limit.hourly_limit
                                    )}
                                </span>
                                <div class="rate-track"><span></span></div>
                            </div>
                            <div
                                class="rate-meter"
                                class:rate-meter-warning={isRateLimitWarning(
                                    session.rate_limit.daily_remaining,
                                    session.rate_limit.daily_limit
                                )}
                                class:rate-meter-low={isRateLimitLow(
                                    session.rate_limit.daily_remaining,
                                    session.rate_limit.daily_limit
                                )}
                                style={rateLimitStyle(
                                    session.rate_limit.daily_remaining,
                                    session.rate_limit.daily_limit
                                )}
                            >
                                <span>
                                    <b>Daily</b>
                                    {rateLimitLabel(session.rate_limit.daily_remaining, session.rate_limit.daily_limit)}
                                </span>
                                <div class="rate-track"><span></span></div>
                            </div>
                        </div>
                    {/if}

                    <div class="vortex-summary">
                        <div
                            class="summary-card account-summary-card"
                            class:premium-summary={!!session.user?.is_premium}
                            class:supporter-summary={!session.user?.is_premium && !!session.user?.is_supporter}
                            title={nexusMembershipBenefitTitle()}
                        >
                            <span class="summary-label">Nexus Account</span>
                            <span class="summary-value">{nexusMembershipLabel()}</span>
                            <span class="summary-note">{nexusMembershipBenefitNote()}</span>
                        </div>
                        <div class="summary-card" class:active-summary={!!vortexStagingPath}>
                            <span class="summary-label">Vortex Deployment</span>
                            <span class="summary-value">{vortexStagingPath ? "Detected" : "Not detected"}</span>
                        </div>
                        <button
                            type="button"
                            class="summary-card summary-action"
                            class:summary-card-selected={catalogMode === "installed" && selectedInstallFilter === "all"}
                            on:click={showInstalledInventory}
                        >
                            <span class="summary-label">Installed</span>
                            <span class="summary-value">{installedCount}</span>
                        </button>
                        <button
                            type="button"
                            class="summary-card summary-action"
                            class:summary-card-selected={selectedInstallFilter === "attention"}
                            class:attention-summary={(catalogMode === "online"
                                ? onlineAttentionCount
                                : installedAttentionCount) > 0}
                            on:click={showCurrentAttention}
                        >
                            <span class="summary-label">Attention</span>
                            <span class="summary-value">
                                {catalogMode === "online" ? onlineAttentionCount : installedAttentionCount}
                            </span>
                            <span class="summary-note">
                                {catalogMode === "online"
                                    ? "Tracked missing, updates, conflicts"
                                    : "Updates, disabled, conflicts"}
                            </span>
                        </button>
                        <div class="summary-card">
                            <span class="summary-label">Vortex / Native / Manual</span>
                            <span class="summary-value">{vortexCount} / {nativeCount} / {manualCount}</span>
                        </div>
                        <button
                            type="button"
                            class="summary-card summary-action"
                            class:summary-card-selected={selectedInstallFilter === "updates" ||
                                selectedInstallFilter === "disabled"}
                            class:update-summary={updateCount > 0 || disabledCount > 0}
                            on:click={showUpdatesOrDisabled}
                        >
                            <span class="summary-label">Updates / Disabled</span>
                            <span class="summary-value">{updateCount} / {disabledCount}</span>
                            <span class="summary-note">Local deployment state</span>
                        </button>
                        <button
                            type="button"
                            class="summary-card summary-action"
                            class:summary-card-selected={selectedInstallFilter === "conflicts"}
                            class:conflict-summary={conflictCount > 0}
                            on:click={showLocalConflicts}
                        >
                            <span class="summary-label">Local Conflicts</span>
                            <span class="summary-value">{conflictCount}</span>
                            <span class="summary-note">
                                {conflictCount > 0 ? "Review duplicate deployments" : "No duplicate installs"}
                            </span>
                        </button>
                    </div>
                </div>
            </details>
        {:else}
            <div class="connect-column">
                <div class="connect-row">
                    <button
                        class="install login-button"
                        disabled={isLoading || isDisconnecting}
                        on:click={connectWithNexus}
                    >
                        {signInPending ? "Waiting for Nexus..." : "Sign in with Nexus"}
                    </button>
                    {#if signInPending}
                        <button on:click={cancelSignIn}>Cancel</button>
                    {/if}
                    <button on:click={openNexusGame}>Open Nexus <LucideExternalLink aria-hidden="true" /></button>
                </div>
                {#if signInLink}
                    <span class="manual-warning">Your browser did not open. Paste this link into it to sign in.</span>
                    <div class="connect-row manual-row">
                        <input
                            class="generic-input key-input"
                            readonly
                            value={signInLink}
                            aria-label="Nexus Mods sign-in link"
                            on:focus={event => event.currentTarget.select()}
                        />
                        <button on:click={copySignInLink}>{signInLinkCopied ? "Copied" : "Copy link"}</button>
                    </div>
                {/if}
                {#if signInPending && !signInFinishing}
                    <span class="manual-warning">
                        Browser didn't open the Manager? On the Nexus Mods page, select Having issues?, copy the code
                        and paste it here.
                    </span>
                    <div class="connect-row manual-row">
                        <input
                            class="generic-input key-input"
                            bind:value={signInCode}
                            placeholder="Code from Nexus Mods"
                            aria-label="Code from Nexus Mods"
                            autocomplete="off"
                            spellcheck="false"
                            on:keydown={event => {
                                if (event.key === "Enter") void submitSignInCode();
                            }}
                        />
                        <button disabled={!signInCode.trim() || signInCodeBusy} on:click={submitSignInCode}>
                            Finish sign-in
                        </button>
                    </div>
                {/if}
            </div>
        {/if}
    </section>

    {#if status}
        <div class="notice live-status">{status}</div>
    {/if}

    {#if session.error}
        <div class="notice warning">{session.error}</div>
    {/if}

    {#if session.is_connected}
        <section class="catalog-panel" class:catalog-has-error={catalogMode === "online" && !!catalogError}>
            <div class="catalog-toolbar">
                <div class="catalog-mode-buttons">
                    <button class:cat-btn-selected={catalogMode === "online"} on:click={() => (catalogMode = "online")}>
                        Discover
                    </button>
                    <button
                        class:cat-btn-selected={catalogMode === "installed"}
                        on:click={() => (catalogMode = "installed")}
                    >
                        Installed ({installedCount})
                    </button>
                </div>
                <div class="view-buttons" class:feed-hidden={catalogMode === "installed"}>
                    <button
                        class="btn-left cat-btn"
                        class:cat-btn-selected={selectedView === "all"}
                        on:click={() => loadMods("all")}
                    >
                        {viewLabel("all")}
                    </button>
                    <button
                        class="cat-btn middle-btn"
                        class:cat-btn-selected={selectedView === "trending"}
                        on:click={() => loadMods("trending")}
                    >
                        {viewLabel("trending")}
                    </button>
                    <button
                        class="cat-btn middle-btn"
                        class:cat-btn-selected={selectedView === "latest_added"}
                        on:click={() => loadMods("latest_added")}
                    >
                        {viewLabel("latest_added")}
                    </button>
                    <button
                        class="btn-right cat-btn"
                        class:cat-btn-selected={selectedView === "latest_updated"}
                        on:click={() => loadMods("latest_updated")}
                    >
                        {viewLabel("latest_updated")}
                    </button>
                </div>
                <button
                    class="cat-btn refresh-btn"
                    disabled={isLoading || isCatalogLoading || isDisconnecting || refreshCooldownSeconds > 0}
                    title={manualRefreshButtonTitle}
                    on:click={() => loadMods(selectedView, true)}
                >
                    <LucideRefreshCw aria-hidden="true" />
                    {manualRefreshButtonLabel}
                </button>
            </div>

            {#if catalogMode === "online" && catalogError}
                <div class="notice request-error catalog-request-error" role="status">
                    <div class="request-error-copy">
                        <strong>{mods.length > 0 ? "Nexus refresh failed" : "Nexus catalog unavailable"}</strong>
                        <span>
                            {mods.length > 0
                                ? `${formatCount(mods.length)} cached mods remain available. These results may predate changes to your Nexus preferences.`
                                : "No results are available for this feed yet."}
                        </span>
                        <small>{catalogError}</small>
                    </div>
                    <button
                        type="button"
                        disabled={isCatalogLoading || isDisconnecting || refreshCooldownSeconds > 0}
                        title={manualRefreshButtonTitle}
                        on:click={() => loadMods(selectedView, true)}
                    >
                        {isCatalogLoading
                            ? "Retrying..."
                            : refreshCooldownSeconds > 0
                              ? `Retry in ${refreshCooldownSeconds}s`
                              : "Retry catalog"}
                    </button>
                </div>
            {/if}

            {#if catalogMode === "online" && isCatalogLoading}
                <div class="loading-line catalog-loading" role="status">
                    <SvgSpinnersBlocksWave />
                    <span>
                        {catalogLoadingMessage}{mods.length > 0 ? " Showing previously available results." : ""}
                    </span>
                </div>
            {/if}

            {#if showFullActionQueue}
                <div class="action-queue" aria-label="Nexus action queue">
                    <button
                        type="button"
                        class="queue-chip"
                        class:queue-chip-hot={endorsementQueueCount > 0}
                        class:queue-chip-selected={catalogMode === "installed" &&
                            selectedInstallFilter === "endorsements"}
                        on:click={showEndorsementQueue}
                    >
                        <b>{endorsementQueueCount}</b>
                        <span>
                            <span>Endorse</span>
                            <small>{endorsementsLoaded ? "Installed Nexus mods" : "Loading state"}</small>
                        </span>
                    </button>
                    <button
                        type="button"
                        class="queue-chip"
                        class:queue-chip-hot={trackedMissingCount > 0}
                        class:queue-chip-selected={catalogMode === "online" && selectedInstallFilter === "tracked"}
                        on:click={showTrackedQueue}
                    >
                        <b>{trackedMissingCount}</b>
                        <span>
                            <span>Tracked Missing</span>
                            <small>{trackedModsLoaded ? "Watch list gaps" : "Loading tracked"}</small>
                        </span>
                    </button>
                    <button
                        type="button"
                        class="queue-chip"
                        class:queue-chip-hot={updateCount > 0}
                        class:queue-chip-selected={selectedInstallFilter === "updates"}
                        on:click={() => {
                            catalogMode = "installed";
                            selectedInstallFilter = "updates";
                        }}
                    >
                        <b>{updateCount}</b>
                        <span>
                            <span>Updates</span>
                            <small>Version review</small>
                        </span>
                    </button>
                    <button
                        type="button"
                        class="queue-chip"
                        class:queue-chip-hot={disabledCount > 0}
                        class:queue-chip-selected={catalogMode === "installed" && selectedInstallFilter === "disabled"}
                        on:click={() => {
                            catalogMode = "installed";
                            selectedInstallFilter = "disabled";
                        }}
                    >
                        <b>{disabledCount}</b>
                        <span>
                            <span>Disabled</span>
                            <small>Local state</small>
                        </span>
                    </button>
                    <button
                        type="button"
                        class="queue-chip"
                        class:queue-chip-hot={conflictCount > 0}
                        class:queue-chip-selected={selectedInstallFilter === "conflicts"}
                        on:click={showLocalConflicts}
                    >
                        <b>{conflictCount}</b>
                        <span>
                            <span>Conflicts</span>
                            <small>Duplicate installs</small>
                        </span>
                    </button>
                </div>
            {:else}
                <div class="action-queue-empty" aria-label="Nexus action queue">
                    <b>Queue clear</b>
                    <span>No endorsements, tracked gaps, updates, disabled mods, or conflicts.</span>
                </div>
            {/if}

            <div class="nexus-filter-row" class:compact-filter-row={!showEmbeddedSearch}>
                {#if showEmbeddedSearch}
                    <input
                        class="generic-input key-input"
                        value={nexusSearchTerm}
                        on:input={event => handleNexusSearchInput((event.currentTarget as HTMLInputElement).value)}
                        placeholder="Search Nexus mods…"
                        aria-label="Search Nexus mods"
                    />
                {/if}
                <select
                    bind:value={selectedNexusCategory}
                    disabled={catalogMode === "installed"}
                    title={catalogMode === "installed"
                        ? "Category filters apply to the online Nexus catalog."
                        : "Filter online Nexus mods by category."}
                    aria-label="Filter by Nexus category"
                >
                    {#each nexusCategoryFilterOptions as option (option.value)}
                        <option value={option.value}>{option.label}</option>
                    {/each}
                </select>
                <select bind:value={selectedInstallFilter} aria-label="Filter by installation state">
                    {#each installFilterOptions as option (option.value)}
                        <option value={option.value}>{option.label}</option>
                    {/each}
                </select>
                <select bind:value={selectedModTypeFilter} aria-label="Filter by mod type">
                    {#each modTypeFilterOptions as option (option.value)}
                        <option value={option.value}>{option.label}</option>
                    {/each}
                </select>
                {#if catalogMode === "online"}
                    <select bind:value={selectedNexusSort} aria-label="Sort Nexus mods">
                        <option value="attention">Sort: attention</option>
                        <option value="updated">Sort: updated</option>
                        <option value="downloads">Sort: downloads</option>
                        <option value="endorsements">Sort: endorsements</option>
                        <option value="name">Sort: name</option>
                        <option value="version">Sort: version</option>
                    </select>
                {:else}
                    <select bind:value={selectedInstalledSort} aria-label="Sort installed mods">
                        <option value="attention">Sort: attention</option>
                        <option value="name">Sort: name</option>
                        <option value="source">Sort: source</option>
                        <option value="location">Sort: location</option>
                        <option value="state">Sort: state</option>
                        <option value="version">Sort: version</option>
                    </select>
                {/if}
                <button class="cat-btn filter-reset-btn" disabled={!hasActiveNexusFilters} on:click={clearNexusFilters}>
                    Clear
                </button>
            </div>

            <div class="notice api-note">
                <span>{nexusCatalogCacheSummary()}</span>
                {#if catalogMode === "online"}
                    <span>
                        {visibleNexusMods.length} shown from {mods.length} known. {onlineAttentionCount > 0
                            ? `${onlineAttentionCount} need attention.`
                            : ""}
                        {trackedModsLoaded ? `${trackedCount} tracked.` : ""}
                        {conflictCount > 0 ? `${conflictCount} in conflicts.` : ""}
                    </span>
                {:else}
                    <span>
                        {visibleInstalledEntries.length} shown from {installedCount} installed. {installedAttentionCount >
                        0
                            ? `${installedAttentionCount} need attention.`
                            : ""}
                        {trackedModsLoaded ? `${trackedCount} tracked.` : ""}
                        {conflictCount > 0 ? `${conflictCount} in conflicts.` : ""}
                    </span>
                {/if}
            </div>

            {#if selectedInstallFilter === "conflicts" && localConflicts.length > 0}
                <div class="conflict-review" aria-live="polite">
                    <div class="conflict-review-head">
                        <div>
                            <span class="detail-section-title">Conflict Review</span>
                            <p>
                                {localConflicts.length} duplicate deployment {localConflicts.length === 1
                                    ? "group"
                                    : "groups"} detected across {conflictCount} installed entries.
                            </p>
                        </div>
                        <button class="cat-btn" on:click={showInstalledInventory}>Show All Installed</button>
                    </div>

                    <div class="conflict-group-list">
                        {#each localConflicts as conflict (conflict.key)}
                            <section class="conflict-group">
                                <div class="conflict-group-title">
                                    <span>{conflict.label}</span>
                                    <small>{conflictGroupSummary(conflict)}</small>
                                </div>

                                {#each conflict.entries as entry (inventoryEntryKey(entry))}
                                    <div class="conflict-entry">
                                        <div class="conflict-entry-main">
                                            <span>{entry.name}</span>
                                            <small>
                                                {describeInstallSource(entry)} · {loaderTypeLabel(entry)} · {entry.expectedLocation}
                                                · {entry.enabled ? "Enabled" : "Disabled"}
                                            </small>
                                            <small>{conflictEntryPath(entry)}</small>
                                        </div>
                                        <div class="conflict-entry-actions">
                                            <span>{entry.version ?? "-"}</span>
                                            <button
                                                class:disable-action={entry.enabled}
                                                disabled={entry.installSource === "vortex" ||
                                                    activeConflictEntryKey === inventoryEntryKey(entry)}
                                                on:click={() => setConflictEntryState(entry, !entry.enabled)}
                                            >
                                                {conflictEntryActionLabel(entry)}
                                            </button>
                                            {#if numericNexusId(entry.nexusModId)}
                                                <button on:click={() => openConflictEntryDetails(entry)}>
                                                    Details
                                                </button>
                                            {/if}
                                            <button on:click={() => openInventoryLocation(entry)}>Open Folder</button>
                                        </div>
                                    </div>
                                {/each}
                            </section>
                        {/each}
                    </div>
                </div>
            {/if}

            <div class="nexus-scroller" aria-live="polite" bind:this={catalogScroller}>
                {#if catalogMode === "online"}
                    {#each visibleNexusMods as mod (mod.mod_id)}
                        {@const match = installedMatch(mod)}
                        {@const updateVerdict = nexusUpdateVerdict(mod, match)}
                        {@const conflict = conflictForEntry(match)}
                        {@const previewCacheVersion = catalogPreviewCacheVersion}
                        {@const previewUrls = catalogPreviewUrls(mod, previewCacheVersion)}
                        {@const previewIndex = catalogPreviewIndex(mod, previewUrls)}
                        {@const previewNotice = catalogPreviewNotice(mod)}
                        {@const categoryBadge = nexusCategorySourceBadge(mod.category_source)}
                        <article class="nexus-card" class:nexus-installed={!!match} class:nexus-conflict={!!conflict}>
                            <div class="thumbnail-frame">
                                <button
                                    class="thumbnail-button"
                                    aria-label={previewUrls.length === 0
                                        ? `Load preview image for ${mod.name}`
                                        : `Open ${mod.name} details`}
                                    title={previewUrls.length === 0
                                        ? "Load real preview from Nexus details"
                                        : `Open ${mod.name} details`}
                                    on:click={event => handleCatalogThumbnailClick(mod, previewUrls, event)}
                                >
                                    <img
                                        class="nexus-img"
                                        src={catalogPreviewImage(mod, previewUrls)}
                                        on:error={handleNexusImageError}
                                        alt=""
                                    />
                                </button>
                                {#if previewUrls.length > 1}
                                    <div class="thumbnail-nav" aria-label={`${mod.name} preview images`}>
                                        <button
                                            type="button"
                                            aria-label="Previous preview image"
                                            title="Previous preview image"
                                            on:click={event => cycleCatalogPreview(mod, previewUrls, -1, event)}
                                        >
                                            <LucideChevronLeft class="thumbnail-icon" aria-hidden="true" />
                                        </button>
                                        <span>
                                            <LucideImages class="thumbnail-icon" aria-hidden="true" />{previewIndex +
                                                1}/{previewUrls.length}
                                        </span>
                                        <button
                                            type="button"
                                            aria-label="Next preview image"
                                            title="Next preview image"
                                            on:click={event => cycleCatalogPreview(mod, previewUrls, 1, event)}
                                        >
                                            <LucideChevronRight class="thumbnail-icon" aria-hidden="true" />
                                        </button>
                                        <button
                                            type="button"
                                            aria-label={`Open current preview image for ${mod.name}`}
                                            title="Open current preview image"
                                            on:click={event => openCatalogPreviewImage(mod, previewUrls, event)}
                                        >
                                            <LucideExternalLink class="thumbnail-icon" aria-hidden="true" />
                                        </button>
                                    </div>
                                {:else if previewUrls.length === 1}
                                    <div
                                        class="thumbnail-count thumbnail-count-action"
                                        aria-label={`${mod.name} has one preview image`}
                                        title="1 preview image"
                                    >
                                        <span class="thumbnail-count-label">
                                            <LucideImages class="thumbnail-icon" aria-hidden="true" />
                                            <span>1</span>
                                        </span>
                                        <button
                                            type="button"
                                            aria-label={`Open current preview image for ${mod.name}`}
                                            title="Open current preview image"
                                            on:click={event => openCatalogPreviewImage(mod, previewUrls, event)}
                                        >
                                            <LucideExternalLink class="thumbnail-icon" aria-hidden="true" />
                                        </button>
                                    </div>
                                {:else}
                                    <div
                                        class="thumbnail-count thumbnail-preview-fetch"
                                        class:thumbnail-count-fallback={previewUrls.length === 0}
                                        aria-label={`${mod.name} uses the local fallback preview image. Load a real preview from cached Nexus details if available.`}
                                        title="Load real preview from Nexus details"
                                    >
                                        <button
                                            type="button"
                                            disabled={activeCatalogPreviewLoadId === mod.mod_id}
                                            on:pointerdown={event => loadCatalogPreview(mod, event)}
                                            on:click={event => loadCatalogPreview(mod, event)}
                                        >
                                            {#if activeCatalogPreviewLoadId === mod.mod_id}
                                                <SvgSpinnersBlocksWave class="thumbnail-icon" aria-hidden="true" />
                                            {:else}
                                                <LucideImages class="thumbnail-icon" aria-hidden="true" />
                                            {/if}
                                            <span>{previewNotice || "Load preview"}</span>
                                        </button>
                                    </div>
                                {/if}
                            </div>

                            <div class="nexus-body">
                                <div class="card-head">
                                    <button class="title-stack title-button" on:click={() => openModDetails(mod)}>
                                        <span class="mod-title">{mod.name}</span>
                                        <span class="mod-byline" title={nexusCategorySourceTitle(mod)}>
                                            {mod.category_name ?? "Nexus"}
                                            {#if categoryBadge}
                                                <span
                                                    class="category-source-badge"
                                                    class:category-source-inferred={mod.category_source === "inferred"}
                                                >
                                                    {categoryBadge}
                                                </span>
                                            {/if}
                                            <span class="byline-divider">·</span>
                                            {mod.loader_type ?? "Unknown type"}
                                            <span class="byline-divider">·</span>
                                            {mod.author ?? mod.uploaded_by ?? "Unknown author"}
                                        </span>
                                    </button>
                                    <div class="card-pills">
                                        {#if conflict}
                                            <span class="source-pill conflict-pill">Conflict</span>
                                        {/if}
                                        <span
                                            class="source-pill"
                                            class:source-vortex={match?.installSource === "vortex"}
                                            class:source-native={match?.installSource === "native"}
                                            class:source-manual={match?.installSource === "manual"}
                                        >
                                            {describeInstallSource(match)}
                                        </span>
                                    </div>
                                </div>

                                <button
                                    class="description-content description-button"
                                    on:click={() => openModDetails(mod)}
                                >
                                    {mod.summary ?? "No summary is available from Nexus for this mod."}
                                </button>

                                <div class="facts">
                                    <span>Version <b>{mod.version ?? "-"}</b></span>
                                    <span>
                                        State <b
                                            title={updateVerdict.reason}
                                            class:update-state-update={updateVerdict.tone === "update"}
                                            class:update-state-current={updateVerdict.tone === "current"}
                                            class:update-state-tracked={updateVerdict.tone === "tracked"}
                                            class:update-state-review={updateVerdict.tone === "review"}
                                        >
                                            {updateVerdict.label}
                                        </b>
                                    </span>
                                    <span>
                                        Updated <b>{formatTimestamp(mod.updated_timestamp, mod.updated_time)}</b>
                                    </span>
                                    <span>Downloads <b>{formatCount(mod.mod_downloads)}</b></span>
                                    <span>Endorsements <b>{formatCount(mod.endorsement_count)}</b></span>
                                </div>

                                <div class="nexus-card-footer">
                                    {#if match}
                                        <label
                                            class="nexus-enable"
                                            class:vortex-disabled={match.installSource === "vortex"}
                                        >
                                            <input
                                                type="checkbox"
                                                checked={match.enabled}
                                                disabled={match.installSource === "vortex"}
                                                on:change={event => toggleMatchedMod(match, event)}
                                            />
                                            <span>{match.enabled ? "Enabled" : "Disabled"}</span>
                                        </label>
                                        <span class="match-detail" class:conflict-detail={!!conflict}>
                                            {conflict
                                                ? `Conflict: ${conflict.entries.length} matching installs`
                                                : `${loaderTypeLabel(match)} in ${match.expectedLocation}`}
                                        </span>
                                    {:else}
                                        <span class="match-detail missing-match">
                                            Not installed in this game folder.
                                        </span>
                                    {/if}

                                    <div class="button-row">
                                        <button
                                            class="track-btn"
                                            disabled={activeNexusTrackId === mod.mod_id}
                                            on:click={() => toggleNexusTracking(mod)}
                                        >
                                            {activeNexusTrackId === mod.mod_id
                                                ? "Saving..."
                                                : isNexusModTracked(mod.mod_id)
                                                  ? "Tracked"
                                                  : "Track"}
                                        </button>
                                        {#if match}
                                            {#if isNexusModEndorsed(mod.mod_id)}
                                                <button class="endorsed-btn" disabled>Endorsed</button>
                                            {:else}
                                                <button
                                                    class="endorse-btn"
                                                    disabled={activeNexusEndorseId === mod.mod_id}
                                                    on:click={() => endorseNexusMod(mod)}
                                                >
                                                    {activeNexusEndorseId === mod.mod_id ? "Endorsing..." : "Endorse"}
                                                </button>
                                            {/if}
                                        {/if}
                                        <button
                                            class="vortex-install-btn"
                                            disabled={activeNexusActionId === mod.mod_id}
                                            on:click={() => installRecommendedWithVortex(mod)}
                                        >
                                            {activeNexusActionId === mod.mod_id
                                                ? "Preparing..."
                                                : vortexActionLabel(mod)}
                                        </button>
                                        {#if previewUrls.length === 0}
                                            <button
                                                class="preview-load-btn"
                                                disabled={activeCatalogPreviewLoadId === mod.mod_id}
                                                title="Load real preview from cached Nexus details"
                                                on:pointerdown={event => loadCatalogPreview(mod, event)}
                                                on:click={event => loadCatalogPreview(mod, event)}
                                            >
                                                {activeCatalogPreviewLoadId === mod.mod_id
                                                    ? "Loading..."
                                                    : previewNotice || "Preview"}
                                            </button>
                                        {/if}
                                        {#if conflict}
                                            <button
                                                class="conflict-review-btn"
                                                on:click={() => reviewLocalConflict(conflict)}
                                            >
                                                Review Conflict
                                            </button>
                                        {/if}
                                        <button class="row-detail-btn" on:click={() => openModDetails(mod)}>
                                            Details
                                        </button>
                                        <button on:click={() => openModPage(mod)}>Open Page</button>
                                    </div>
                                </div>
                            </div>
                        </article>
                    {/each}
                {:else}
                    {#each visibleInstalledEntries as entry (inventoryEntryKey(entry))}
                        {@const entryNexusModId = numericNexusId(entry.nexusModId)}
                        {@const inventoryVerdict = inventoryUpdateVerdict(entry)}
                        {@const conflict = conflictForEntry(entry)}
                        <article
                            class="nexus-card inventory-card"
                            class:nexus-installed={entry.enabled}
                            class:nexus-conflict={!!conflict}
                        >
                            <div class="inventory-icon">
                                <span>{entry.loaderType === "bepinex-plugin" ? "BEP" : "RED"}</span>
                            </div>

                            <div class="nexus-body">
                                <div class="card-head">
                                    <div class="title-stack">
                                        <span class="mod-title">{entry.name}</span>
                                        <span class="mod-byline">
                                            {loaderTypeLabel(entry)} · {entry.author ?? "Unknown author"}
                                        </span>
                                    </div>
                                    <div class="card-pills">
                                        {#if conflict}
                                            <span class="source-pill conflict-pill">Conflict</span>
                                        {/if}
                                        <span
                                            class="source-pill"
                                            class:source-vortex={entry.installSource === "vortex"}
                                            class:source-native={entry.installSource === "native"}
                                            class:source-manual={entry.installSource === "manual"}
                                        >
                                            {describeInstallSource(entry)}
                                        </span>
                                    </div>
                                </div>

                                <div class="facts inventory-facts">
                                    <span>Version <b>{entry.version ?? "-"}</b></span>
                                    <span>
                                        Update <b
                                            title={inventoryVerdict.reason}
                                            class:update-state-update={inventoryVerdict.tone === "update"}
                                            class:update-state-current={inventoryVerdict.tone === "current"}
                                            class:update-state-review={inventoryVerdict.tone === "review"}
                                        >
                                            {inventoryVerdict.label}
                                        </b>
                                    </span>
                                    <span>Location <b>{entry.expectedLocation}</b></span>
                                    <span>State <b>{entry.enabled ? "Enabled" : "Disabled"}</b></span>
                                    <span>Store <b>{entry.store}</b></span>
                                </div>

                                {#if entry.vortexPackage}
                                    <span class="description-content">Vortex package: {entry.vortexPackage}</span>
                                {:else if entry.packagePath}
                                    <span class="description-content">{entry.packagePath}</span>
                                {:else}
                                    <span class="description-content">
                                        {entry.assemblyPath ?? "No package path was detected."}
                                    </span>
                                {/if}

                                <div class="nexus-card-footer">
                                    <label
                                        class="nexus-enable"
                                        class:vortex-disabled={entry.installSource === "vortex"}
                                    >
                                        <input
                                            type="checkbox"
                                            checked={entry.enabled}
                                            disabled={entry.installSource === "vortex"}
                                            on:change={event => toggleMatchedMod(entry, event)}
                                        />
                                        <span>{entry.enabled ? "Enabled" : "Disabled"}</span>
                                    </label>
                                    <span class="match-detail" class:conflict-detail={!!conflict}>
                                        {conflict
                                            ? `Conflict: ${conflict.entries.length} matching installs`
                                            : entry.installSource === "vortex"
                                              ? "Managed by Vortex deployment metadata"
                                              : "Managed by Modstoke Manager"}
                                    </span>

                                    <div class="button-row">
                                        <button on:click={() => openInventoryLocation(entry)}>Open Folder</button>
                                        {#if entryNexusModId}
                                            <button
                                                class="track-btn"
                                                disabled={activeNexusTrackId === entryNexusModId}
                                                on:click={() => toggleInstalledTracking(entry)}
                                            >
                                                {activeNexusTrackId === entryNexusModId
                                                    ? "Saving..."
                                                    : isNexusModTracked(entryNexusModId)
                                                      ? "Tracked"
                                                      : "Track"}
                                            </button>
                                            {#if isNexusModEndorsed(entryNexusModId)}
                                                <button class="endorsed-btn" disabled>Endorsed</button>
                                            {:else}
                                                <button
                                                    class="endorse-btn"
                                                    disabled={activeNexusEndorseId === entryNexusModId}
                                                    on:click={() => endorseInstalledEntry(entry)}
                                                >
                                                    {activeNexusEndorseId === entryNexusModId
                                                        ? "Endorsing..."
                                                        : "Endorse"}
                                                </button>
                                            {/if}
                                            <button
                                                class="row-detail-btn"
                                                on:click={() => openInstalledEntryDetails(entry)}
                                            >
                                                Details
                                            </button>
                                            <button
                                                on:click={() =>
                                                    shell.open(
                                                        `https://www.nexusmods.com/sonsoftheforest/mods/${entryNexusModId}`
                                                    )}
                                            >
                                                Nexus Page
                                            </button>
                                        {/if}
                                        {#if conflict}
                                            <button
                                                class="conflict-review-btn"
                                                on:click={() => reviewLocalConflict(conflict)}
                                            >
                                                Review Conflict
                                            </button>
                                        {/if}
                                    </div>
                                </div>
                            </div>
                        </article>
                    {/each}
                {/if}

                {#if (catalogMode === "online" && !isCatalogLoading && visibleNexusMods.length === 0) || (catalogMode === "installed" && visibleInstalledEntries.length === 0)}
                    <div class="notice empty-nexus empty-nexus-panel">
                        <div class="empty-nexus-copy">
                            <span>{nexusEmptyTitle}</span>
                            <small>{nexusEmptyDetail}</small>
                        </div>
                        {#if nexusEmptyChips.length > 0}
                            <div class="empty-nexus-chips" aria-label="Active Nexus catalog context">
                                {#each nexusEmptyChips as chip (chip)}
                                    <span>{chip}</span>
                                {/each}
                            </div>
                        {/if}
                        {#if hasActiveNexusFilters}
                            <button type="button" class="cat-btn empty-nexus-clear" on:click={clearNexusFilters}>
                                Clear filters
                            </button>
                        {/if}
                    </div>
                {/if}
            </div>
        </section>
    {:else}
        <div class="notice">
            Nexus login is required before this section can compare Vortex packages against native installs.
        </div>
    {/if}
</div>

{#if selectedMod}
    <div class="detail-backdrop" role="presentation">
        <button
            class="detail-backdrop-dismiss"
            type="button"
            tabindex="-1"
            aria-label="Close Nexus mod details"
            on:click={closeModDetails}
        ></button>
        <div
            class="detail-panel"
            role="dialog"
            aria-modal="true"
            aria-labelledby="nexus-detail-title"
            tabindex="-1"
            use:modalFocus={{ generation: detailGeneration, close: closeModDetails }}
        >
            <div class="detail-header">
                <div class="detail-title">
                    <span class="panel-title" id="nexus-detail-title">
                        {selectedModDetails?.name ?? selectedMod.name}
                    </span>
                    <span class="panel-subtitle" title={nexusCategorySourceTitle(selectedModDetails ?? selectedMod)}>
                        {selectedModDetails?.category_name ?? selectedMod.category_name ?? "Nexus"}
                        {#if nexusCategorySourceBadge(selectedModDetails?.category_source ?? selectedMod.category_source)}
                            <span
                                class="category-source-badge"
                                class:category-source-inferred={(selectedModDetails?.category_source ??
                                    selectedMod.category_source) === "inferred"}
                            >
                                {nexusCategorySourceBadge(
                                    selectedModDetails?.category_source ?? selectedMod.category_source
                                )}
                            </span>
                        {/if}
                        <span class="byline-divider">·</span>
                        {selectedModDetails?.loader_type ?? selectedMod.loader_type ?? "Unknown type"}
                        <span class="byline-divider">·</span>
                        {selectedModDetails?.author ??
                            selectedModDetails?.uploaded_by ??
                            selectedMod.author ??
                            selectedMod.uploaded_by ??
                            "Unknown author"}
                    </span>
                </div>
                <div class="detail-header-actions">
                    {#if detailBackStack.length > 0}
                        <button class="back-detail" on:click={openPreviousDetail}>Back</button>
                    {/if}
                    <details class="detail-page-menu">
                        <summary>On Nexus <LucideChevronDown aria-hidden="true" /></summary>
                        <div class="detail-link-actions" aria-label="Nexus page sections">
                            <span class="detail-link-heading">On Nexus Mods</span>
                            {#each nexusSurfaceLinks as surface (surface.key)}
                                <button
                                    title={surface.title}
                                    on:click={() =>
                                        surface.key === "files"
                                            ? openSelectedDownloadPage()
                                            : openSelectedModTab(surface.key)}
                                >
                                    <span>{surface.label}</span>
                                    <small>{surface.status}</small>
                                </button>
                            {/each}
                        </div>
                    </details>
                    <button class="close-detail" on:click={closeModDetails} aria-label="Close Nexus mod details">
                        <LucideX aria-hidden="true" /> Close
                    </button>
                </div>
            </div>

            <div class="detail-section-nav" aria-label="Detail sections">
                <button type="button" on:click={() => scrollDetailSection("description")}>
                    <span>Description</span>
                    <b>
                        {detailLoadingSections.includes("description")
                            ? "Loading"
                            : detailErrors.description
                              ? "Unavailable"
                              : selectedDetailDescriptionCanToggle
                                ? "Long"
                                : "Ready"}
                    </b>
                </button>
                <button type="button" on:click={() => scrollDetailSection("files")}>
                    <span>Files</span>
                    <b>
                        {detailLoadingSections.includes("files")
                            ? "Loading"
                            : detailErrors.files
                              ? "Unavailable"
                              : selectedModFiles.length}
                    </b>
                </button>
                <button type="button" on:click={() => scrollDetailSection("dependencies")}>
                    <span>Dependencies</span>
                    <b>{detailDependencyNavText}</b>
                </button>
                <button type="button" on:click={() => scrollDetailSection("plan")}>
                    <span>Plan</span>
                    <b>{installPlanToneLabel(selectedInstallPlan.tone)}</b>
                </button>
                <button type="button" on:click={() => scrollDetailSection("changelog")}>
                    <span>Changelog</span>
                    <b>
                        {detailLoadingSections.includes("changelog")
                            ? "Loading"
                            : detailErrors.changelog
                              ? "Unavailable"
                              : selectedChangelogs.length}
                    </b>
                </button>
                <button type="button" on:click={() => scrollDetailSection("deployment")}>
                    <span>Deploy</span>
                    <b>{selectedNexusFile ? "Ready" : "Choose file"}</b>
                </button>
            </div>

            {#if isDetailLoading}
                <div class="loading-line">
                    <SvgSpinnersBlocksWave />
                    <span>Loading mod details...</span>
                </div>
            {/if}

            <div class="detail-grid">
                <div class="detail-main">
                    <div class="detail-media-frame">
                        <img
                            class="detail-img"
                            src={selectedDetailPreviewImage(currentDetailPreviewUrls)}
                            on:error={event => handleNexusImageError(event, NEXUS_DETAIL_PLACEHOLDER_IMAGE)}
                            alt=""
                        />
                        {#if currentDetailPreviewUrls.length > 0}
                            <div
                                class="detail-media-nav"
                                class:detail-media-nav-single={currentDetailPreviewUrls.length === 1}
                                aria-label={`${selectedMod.name} preview images`}
                            >
                                {#if currentDetailPreviewUrls.length > 1}
                                    <button
                                        type="button"
                                        aria-label="Previous detail preview image"
                                        title="Previous preview image"
                                        on:click={event =>
                                            cycleSelectedDetailPreview(currentDetailPreviewUrls, -1, event)}
                                    >
                                        <LucideChevronLeft class="detail-media-icon" aria-hidden="true" />
                                    </button>
                                {/if}
                                <span>
                                    <LucideImages
                                        class="detail-media-icon"
                                        aria-hidden="true"
                                    />{currentDetailPreviewIndex + 1}/{currentDetailPreviewUrls.length}
                                </span>
                                {#if currentDetailPreviewUrls.length > 1}
                                    <button
                                        type="button"
                                        aria-label="Next detail preview image"
                                        title="Next preview image"
                                        on:click={event =>
                                            cycleSelectedDetailPreview(currentDetailPreviewUrls, 1, event)}
                                    >
                                        <LucideChevronRight class="detail-media-icon" aria-hidden="true" />
                                    </button>
                                {/if}
                                <button
                                    type="button"
                                    aria-label="Open current detail preview image"
                                    title="Open current preview image"
                                    on:click={openSelectedDetailPreviewImage}
                                >
                                    <LucideExternalLink class="detail-media-icon" aria-hidden="true" />
                                </button>
                            </div>
                        {/if}
                    </div>
                    {#if currentDetailPreviewUrls.length > 1}
                        <div class="detail-media-strip" aria-label={`${selectedMod.name} preview thumbnails`}>
                            {#each currentDetailPreviewUrls as previewUrl, previewIndex (previewUrl)}
                                <button
                                    type="button"
                                    class:detail-media-thumb-active={previewIndex === currentDetailPreviewIndex}
                                    aria-label={`Show preview image ${previewIndex + 1} of ${currentDetailPreviewUrls.length}`}
                                    aria-pressed={previewIndex === currentDetailPreviewIndex}
                                    on:click={() => selectSelectedDetailPreview(previewIndex)}
                                >
                                    <img
                                        src={previewUrl}
                                        on:error={event => handleNexusImageError(event, NEXUS_PLACEHOLDER_IMAGE)}
                                        alt=""
                                    />
                                    <span>{previewIndex + 1}</span>
                                </button>
                            {/each}
                        </div>
                    {/if}

                    <div class="detail-text" tabindex="-1" bind:this={detailDescriptionSectionElement}>
                        <div class="detail-text-head">
                            <span class="detail-section-title">Directions / Description</span>
                            {#if selectedDetailDescriptionCanToggle}
                                <button
                                    class="description-toggle"
                                    type="button"
                                    on:click={() => (detailDescriptionExpanded = !detailDescriptionExpanded)}
                                >
                                    {detailDescriptionExpanded ? "Show Less" : "Show More"}
                                </button>
                            {/if}
                        </div>
                        {#if detailErrors.description}
                            <div class="notice request-error" role="status">
                                <div class="request-error-copy">
                                    <strong>Full description unavailable</strong>
                                    <span>Available mod information is kept below.</span>
                                    <small>{detailErrors.description}</small>
                                </div>
                                <button
                                    type="button"
                                    disabled={detailLoadingSections.includes("description")}
                                    on:click={() => retryDetailSection("description")}
                                >
                                    {detailLoadingSections.includes("description")
                                        ? "Retrying..."
                                        : "Retry description"}
                                </button>
                            </div>
                        {/if}
                        <div
                            class="nexus-rich-text"
                            class:detail-description-collapsed={selectedDetailDescriptionCanToggle &&
                                !detailDescriptionExpanded}
                        >
                            {@html selectedDetailDescriptionHtml}
                        </div>
                    </div>

                    <div
                        class:changelog-compact-note={selectedChangelogs.length === 0 && !detailErrors.changelog}
                        class:changelog-box={selectedChangelogs.length > 0 || !!detailErrors.changelog}
                        tabindex="-1"
                        bind:this={detailChangelogSectionElement}
                    >
                        <span class="detail-section-title">Changelog</span>
                        {#if detailErrors.changelog}
                            <div class="notice request-error" role="status">
                                <div class="request-error-copy">
                                    <strong>Changelog unavailable</strong>
                                    <small>{detailErrors.changelog}</small>
                                </div>
                                <button
                                    type="button"
                                    disabled={detailLoadingSections.includes("changelog")}
                                    on:click={() => retryDetailSection("changelog")}
                                >
                                    {detailLoadingSections.includes("changelog") ? "Retrying..." : "Retry changelog"}
                                </button>
                            </div>
                        {:else if detailLoadingSections.includes("changelog")}
                            <span class="dependency-empty">Loading changelog...</span>
                        {:else if selectedChangelogs.length === 0}
                            <span class="dependency-empty">
                                No API-listed changelog entries were returned for this mod.
                            </span>
                        {/if}
                        {#each selectedChangelogs as changelog (`${changelog.version}:${changelog.updated_at ?? ""}`)}
                            <div class="changelog-row">
                                <span>{changelog.version}</span>
                                <div class="nexus-rich-text changelog-rich-text">
                                    {@html renderNexusRichText(changelog.changes, "No changelog text was returned.")}
                                </div>
                            </div>
                        {/each}
                    </div>
                </div>

                <div class="detail-side" class:detail-side-dependencies-first={detailDependenciesFirst}>
                    <div class="detail-facts">
                        <span>Version <b>{selectedModDetails?.version ?? "-"}</b></span>
                        <span>Type <b>{selectedModDetails?.loader_type ?? "Unknown"}</b></span>
                        <span>
                            Update <b
                                title={selectedModUpdateReason()}
                                class:update-state-update={selectedModUpdateTone() === "update"}
                                class:update-state-current={selectedModUpdateTone() === "current"}
                                class:update-state-tracked={selectedModUpdateTone() === "tracked"}
                                class:update-state-review={selectedModUpdateTone() === "review"}
                            >
                                {selectedModUpdateLabel()}
                            </b>
                        </span>
                        <span>Tracked <b>{isNexusModTracked(selectedMod.mod_id) ? "Yes" : "No"}</b></span>
                        <span>
                            Updated <b>
                                {formatTimestamp(
                                    selectedModDetails?.updated_timestamp,
                                    selectedModDetails?.updated_time
                                )}
                            </b>
                        </span>
                        <span>Downloads <b>{formatCount(selectedModDetails?.mod_downloads)}</b></span>
                        <span>Installed <b>{describeInstallSource(installedMatch(selectedMod))}</b></span>
                        <span>
                            Dependencies <b
                                class:update-state-update={totalDependencyIssueCount > 0}
                                class:update-state-tracked={(totalDependencyReviewCount > 0 ||
                                    nestedDependencyCheckPending ||
                                    apiDependencyNeedsReview) &&
                                    totalDependencyIssueCount === 0}
                                class:update-state-current={(resolvedDependencies.length > 0 ||
                                    resolvedNestedDependencies.length > 0 ||
                                    authorRequirementDetectedCount > 0) &&
                                    totalDependencyIssueCount === 0 &&
                                    totalDependencyReviewCount === 0 &&
                                    !nestedDependencyCheckPending &&
                                    !apiDependencyNeedsReview}
                            >
                                {dependencySummaryText}
                            </b>
                        </span>
                    </div>

                    <div
                        class="install-plan"
                        class:install-plan-ready={selectedInstallPlan.tone === "ready"}
                        class:install-plan-review={selectedInstallPlan.tone === "review"}
                        class:install-plan-blocked={selectedInstallPlan.tone === "blocked"}
                        bind:this={detailInstallPlanSectionElement}
                        tabindex="-1"
                    >
                        <div class="install-plan-head">
                            <span class="detail-section-title">Install Plan</span>
                            <b>{installPlanToneLabel(selectedInstallPlan.tone)}</b>
                        </div>
                        <label class="install-placement-control">
                            <span>Placement</span>
                            <select
                                bind:value={selectedInstallPlacement}
                                aria-label="Install placement override"
                                disabled={!selectedNexusFile}
                            >
                                {#each INSTALL_PLACEMENTS as placement (placement)}
                                    <option value={placement}>{installPlacementLabel(placement)}</option>
                                {/each}
                            </select>
                        </label>
                        <div class="install-plan-facts">
                            <span>Action <b>{selectedInstallPlan.action}</b></span>
                            <span>Placement <b>{selectedInstallPlan.placement}</b></span>
                            <span>Target <b>{selectedInstallPlan.target}</b></span>
                            <span class="install-plan-file-fact">File <b>{selectedInstallFileLabel}</b></span>
                            <span>File ID <b>{selectedNexusFile?.file_id ?? "-"}</b></span>
                            <span>File version <b>{selectedFileVersionLabel}</b></span>
                            <span>Uploaded <b>{selectedFileUploadedLabel}</b></span>
                            <span>Size <b>{selectedFileSizeLabel}</b></span>
                            <span>
                                API deps <b title={apiDependencyReadinessText}>{resolvedDependencies.length}</b>
                            </span>
                            <span>
                                Author hints <b title={authorRequirementReadinessText}>
                                    {authorRequirementReadinessText}
                                </b>
                            </span>
                            <span>
                                Instructions <b>
                                    {selectedAuthorInstructions.length > 0
                                        ? `${selectedAuthorInstructions.length} found`
                                        : "Review text"}
                                </b>
                            </span>
                            <span class="install-plan-file-fact">
                                Nested <b title={nestedDependencyReadinessText}>{nestedDependencyReadinessText}</b>
                            </span>
                        </div>
                        <div class="install-plan-notes">
                            {#each selectedInstallPlan.notes as note (note)}
                                <span>{note}</span>
                            {/each}
                        </div>
                        {#if selectedAuthorInstructions.length > 0}
                            <div class="author-instructions" aria-label="Author installation instructions">
                                <div class="author-instructions-head">
                                    <span class="detail-section-title">Author Instructions</span>
                                    <b>{selectedAuthorInstructions.length}</b>
                                </div>
                                <div class="author-instruction-list">
                                    {#each selectedAuthorInstructions as instruction (instruction.key)}
                                        <button
                                            type="button"
                                            class="author-instruction-row"
                                            class:author-instruction-warning={instruction.kind === "warning"}
                                            class:author-instruction-requirement={instruction.kind === "requirement"}
                                            title={`${instruction.source}: ${instruction.detail}`}
                                            on:click={() => scrollDetailSection(instruction.target)}
                                        >
                                            <small>{instruction.source} · {instruction.kind}</small>
                                            <span>{instruction.title}</span>
                                            <p>{instruction.detail}</p>
                                        </button>
                                    {/each}
                                </div>
                            </div>
                        {/if}
                    </div>

                    {#if selectedInstallConflict}
                        <div class="detail-conflict-box" aria-live="polite">
                            <div class="detail-conflict-head">
                                <div>
                                    <span class="detail-section-title">Local Conflict</span>
                                    <small>
                                        Review the duplicate deployment group before handing this file to Vortex.
                                    </small>
                                </div>
                                <button
                                    class="conflict-review-btn"
                                    type="button"
                                    on:click={() => reviewLocalConflict(selectedInstallConflict)}
                                >
                                    Review Conflict
                                </button>
                                <b>{selectedInstallConflict.entries.length} installs</b>
                            </div>
                            <span class="detail-conflict-note">
                                {selectedInstallConflict.label} · {conflictGroupSummary(selectedInstallConflict)}
                            </span>

                            <div class="detail-conflict-list">
                                {#each selectedInstallConflict.entries as entry (inventoryEntryKey(entry))}
                                    <div class="conflict-entry">
                                        <div class="conflict-entry-main">
                                            <span>{entry.name}</span>
                                            <small>
                                                {describeInstallSource(entry)} · {loaderTypeLabel(entry)} · {entry.expectedLocation}
                                                · {entry.enabled ? "Enabled" : "Disabled"}
                                            </small>
                                            <small>{conflictEntryPath(entry)}</small>
                                        </div>
                                        <div class="conflict-entry-actions">
                                            <span>{entry.version ?? "-"}</span>
                                            <button
                                                class:disable-action={entry.enabled}
                                                disabled={entry.installSource === "vortex" ||
                                                    activeConflictEntryKey === inventoryEntryKey(entry)}
                                                on:click={() => setConflictEntryState(entry, !entry.enabled)}
                                            >
                                                {conflictEntryActionLabel(entry)}
                                            </button>
                                            {#if numericNexusId(entry.nexusModId)}
                                                <button on:click={() => openConflictEntryDetails(entry)}>
                                                    Details
                                                </button>
                                            {/if}
                                            <button on:click={() => openInventoryLocation(entry)}>Open Folder</button>
                                        </div>
                                    </div>
                                {/each}
                            </div>
                        </div>
                    {/if}

                    <div class="file-picker" tabindex="-1" bind:this={detailFilesSectionElement}>
                        <div class="file-picker-head">
                            <span class="detail-section-title">Files</span>
                            {#if selectedFileCanUseRecommended}
                                <button
                                    class="use-recommended-file-btn"
                                    type="button"
                                    title={selectedFileRecommendedActionTitle}
                                    on:click={selectRecommendedNexusFile}
                                >
                                    Use Recommended
                                </button>
                            {/if}
                        </div>
                        {#if detailErrors.files}
                            <div class="notice request-error" role="status">
                                <div class="request-error-copy">
                                    <strong>Downloadable files unavailable</strong>
                                    <span>Retry to check which files Nexus offers for this mod.</span>
                                    <small>{detailErrors.files}</small>
                                </div>
                                <button
                                    type="button"
                                    disabled={detailLoadingSections.includes("files")}
                                    on:click={() => retryDetailSection("files")}
                                >
                                    {detailLoadingSections.includes("files") ? "Retrying..." : "Retry files"}
                                </button>
                            </div>
                        {/if}
                        <div class="file-readiness-grid" aria-label="File choice summary">
                            <span
                                class="file-readiness-chip"
                                class:file-readiness-ok={selectedModFiles.length > 0 && selectedFileReviewCount === 0}
                                class:file-readiness-review={selectedFileReviewCount > 0}
                                class:file-readiness-warn={!!detailErrors.files}
                                title={fileChoiceReadinessText}
                            >
                                <small>Files</small>
                                <b>
                                    {selectedModFiles.length === 0 &&
                                    (detailErrors.files || detailLoadingSections.includes("files"))
                                        ? "—"
                                        : selectedModFiles.length}
                                </b>
                                <span>{fileChoiceReadinessText}</span>
                            </span>
                            <span
                                class="file-readiness-chip"
                                class:file-readiness-ok={!!selectedNexusFile && !isReviewNexusFile(selectedNexusFile)}
                                class:file-readiness-review={!!selectedNexusFile &&
                                    isReviewNexusFile(selectedNexusFile)}
                                class:file-readiness-warn={!selectedNexusFile && selectedModFiles.length > 0}
                                title={selectedFileReadinessText}
                            >
                                <small>Selected</small>
                                <b>{selectedNexusFile ? "1" : "0"}</b>
                                <span>{selectedFileReadinessText}</span>
                            </span>
                            <span
                                class="file-readiness-chip"
                                class:file-readiness-ok={selectedModFiles.length > 0 && selectedFileReviewCount === 0}
                                class:file-readiness-review={selectedFileReviewCount > 0}
                                title={fileReviewReadinessText}
                            >
                                <small>Review</small>
                                <b>{selectedFileReviewCount}</b>
                                <span>{fileReviewReadinessText}</span>
                            </span>
                        </div>
                        <div class="file-filter-row" aria-label="File choice filters">
                            <button
                                type="button"
                                class:file-filter-selected={selectedFileListFilter === "all"}
                                aria-pressed={selectedFileListFilter === "all"}
                                disabled={selectedModFiles.length === 0}
                                on:click={() => (selectedFileListFilter = "all")}
                            >
                                All <b>{selectedModFiles.length}</b>
                            </button>
                            <button
                                type="button"
                                class:file-filter-selected={selectedFileListFilter === "main"}
                                aria-pressed={selectedFileListFilter === "main"}
                                disabled={selectedFileRecommendedCount === 0}
                                on:click={() => (selectedFileListFilter = "main")}
                            >
                                Main <b>{selectedFileRecommendedCount}</b>
                            </button>
                            <button
                                type="button"
                                class:file-filter-selected={selectedFileListFilter === "review"}
                                aria-pressed={selectedFileListFilter === "review"}
                                disabled={selectedFileReviewCount === 0}
                                on:click={() => (selectedFileListFilter = "review")}
                            >
                                Review <b>{selectedFileReviewCount}</b>
                            </button>
                            <button
                                type="button"
                                class:file-filter-selected={selectedFileListFilter === "selected"}
                                aria-pressed={selectedFileListFilter === "selected"}
                                disabled={!selectedNexusFile}
                                on:click={() => (selectedFileListFilter = "selected")}
                            >
                                Selected <b>{selectedNexusFile ? 1 : 0}</b>
                            </button>
                        </div>
                        {#if selectedModFiles.length === 0 && !detailLoadingSections.includes("files") && !detailErrors.files}
                            <div class="notice empty-nexus">No downloadable files were returned by Nexus.</div>
                        {:else if selectedModFiles.length > 0 && displayedSelectedModFiles.length === 0 && !detailLoadingSections.includes("files")}
                            <div class="notice empty-nexus">
                                No {describeFileListFilter(selectedFileListFilter)} match this file set.
                            </div>
                        {/if}

                        {#if displayedSelectedModFiles.length > 0}
                            <div class="file-row-list">
                                {#each displayedSelectedModFiles as file (file.file_id)}
                                    <button
                                        class="file-row"
                                        class:file-row-selected={selectedFileId === file.file_id}
                                        class:file-row-recommended={recommendedNexusFileId === file.file_id}
                                        class:file-row-review={isReviewNexusFile(file)}
                                        on:click={() => selectNexusFile(file.file_id)}
                                    >
                                        <span class="file-row-head">
                                            <span class="file-name">{file.name}</span>
                                            {#if fileChoiceBadge(file, recommendedNexusFileId)}
                                                <b>{fileChoiceBadge(file, recommendedNexusFileId)}</b>
                                            {/if}
                                        </span>
                                        <span class="file-meta">
                                            {fileChoiceCategoryLabel(file)} · v{fileVersionLabel(file)} · {formatSizeKb(
                                                file.size
                                            )}
                                        </span>
                                    </button>
                                {/each}
                            </div>
                        {/if}
                    </div>

                    {#snippet selectedFileNotesBlock()}
                        {#if selectedFileNotesAvailable}
                            <div class="selected-file-notes">
                                <div class="selected-file-notes-head">
                                    <span class="detail-section-title">Selected File Notes</span>
                                    <b>{selectedFileVersionLabel}</b>
                                </div>
                                <span class="selected-file-notes-subtitle" title={selectedInstallFileLabel}>
                                    {selectedInstallFileLabel}
                                </span>
                                {#if selectedFileDescriptionHtml}
                                    <div class="nexus-rich-text selected-file-rich-text">
                                        {@html selectedFileDescriptionHtml}
                                    </div>
                                {/if}
                                {#if selectedFileChangelogHtml}
                                    <div class="selected-file-changelog">
                                        <span>File changelog</span>
                                        <div class="nexus-rich-text selected-file-rich-text">
                                            {@html selectedFileChangelogHtml}
                                        </div>
                                    </div>
                                {/if}
                            </div>
                        {/if}
                    {/snippet}

                    {#snippet authorRequirementSectionBlock()}
                        {#if selectedAuthorRequirements.length > 0}
                            <div class="author-requirement-section">
                                <span class="dependency-subtitle">Author requirement hints</span>
                                {#each selectedAuthorRequirements as requirement (requirement.key)}
                                    <div
                                        class="author-requirement-row"
                                        class:author-requirement-detected={requirement.status === "detected"}
                                        class:author-requirement-warning={requirement.status === "warning"}
                                    >
                                        <div class="author-requirement-main">
                                            <span>{requirement.label}</span>
                                            <small>
                                                {requirement.source}{requirement.mod_id
                                                    ? ` · Mod ${requirement.mod_id}`
                                                    : ""} · {requirement.status === "detected"
                                                    ? "Detected locally"
                                                    : requirement.status === "warning"
                                                      ? "Compatibility warning"
                                                      : "Review manually"}
                                            </small>
                                            {#if requirement.detail}
                                                <small>{requirement.detail}</small>
                                            {/if}
                                            {#if requirement.excerpt}
                                                <small class="author-requirement-excerpt">
                                                    Matched: {requirement.excerpt}
                                                </small>
                                            {/if}
                                        </div>
                                        {#if requirement.mod_id || requirement.url || requirement.match}
                                            <button on:click={() => openAuthorRequirement(requirement)}>
                                                {requirement.mod_id ? "Details" : requirement.match ? "Folder" : "Open"}
                                            </button>
                                        {/if}
                                    </div>
                                {/each}
                                <span class="dependency-empty">
                                    These came from Nexus author text, selected file notes, or changelog text and are
                                    not API dependency rows.
                                </span>
                            </div>
                        {/if}
                    {/snippet}

                    {#snippet dependencyAlternativesBlock(dependency: ResolvedDependency)}
                        {#if dependency.candidates && dependency.candidates.length > 0}
                            <details class="dependency-alternatives">
                                <summary>Accepts one of {dependency.candidates.length} compatible files</summary>
                                {#each dependency.candidates as candidate}
                                    <div class="dependency-alternative">
                                        <span>
                                            {candidate.mod_name} · {candidate.file_name ??
                                                candidate.group_name ??
                                                "Candidate file"}
                                            {dependencyRequirementLabel(candidate)
                                                ? `· ${dependencyRequirementLabel(candidate)}`
                                                : ""}
                                        </span>
                                        {#if candidate.mod_id}
                                            <button
                                                type="button"
                                                on:click={() =>
                                                    openDependencyDetails(resolveDependencyStatus(candidate))}
                                            >
                                                Details
                                            </button>
                                        {/if}
                                    </div>
                                {/each}
                            </details>
                        {/if}
                    {/snippet}

                    {#snippet dependencyBoxBlock()}
                        <div class="dependency-box" tabindex="-1" bind:this={detailDependenciesSectionElement}>
                            <div class="dependency-box-head">
                                <span class="detail-section-title">Dependencies</span>
                                {#if selectedDependencyLookupState === "failed" && selectedFileId !== null}
                                    <button
                                        type="button"
                                        on:click={() =>
                                            selectedFileId !== null && loadDependenciesForFile(selectedFileId)}
                                    >
                                        Retry Lookup
                                    </button>
                                {/if}
                                <button
                                    type="button"
                                    disabled={!nestedDependencyCheckPending || isResolvingNestedDependencies}
                                    title={nestedDependencyCheckAvailable()
                                        ? nestedDependencyTraversal?.status === "complete"
                                            ? "All discovered dependency file IDs have been checked"
                                            : `Check up to ${NESTED_DEPENDENCY_BATCH_SIZE} remaining files; continue up to ${NESTED_DEPENDENCY_DEPTH_STEP} deeper levels when needed`
                                        : "No dependency file IDs were returned for recursive checks"}
                                    on:click={resolveNestedDependencies}
                                >
                                    {isResolvingNestedDependencies
                                        ? "Checking..."
                                        : nestedDependencyTraversal?.status === "failed"
                                          ? "Retry Check"
                                          : nestedDependencyTraversal?.status === "partial"
                                            ? `Check Next ${NESTED_DEPENDENCY_BATCH_SIZE}`
                                            : nestedDependencyTraversal?.status === "complete"
                                              ? "Checked"
                                              : "Check Nested"}
                                </button>
                            </div>
                            <div class="dependency-readiness-grid" aria-label="Dependency readiness summary">
                                <span
                                    class="dependency-readiness-chip"
                                    class:dependency-readiness-ok={resolvedDependencies.length > 0 &&
                                        dependencyIssueCount === 0 &&
                                        dependencyReviewCount === 0}
                                    class:dependency-readiness-warn={dependencyIssueCount > 0}
                                    class:dependency-readiness-review={(dependencyReviewCount > 0 ||
                                        apiDependencyNeedsReview) &&
                                        dependencyIssueCount === 0}
                                    title={apiDependencyReadinessText}
                                >
                                    <small>API</small>
                                    <b>{resolvedDependencies.length}</b>
                                    <span>{apiDependencyReadinessText}</span>
                                </span>
                                <span
                                    class="dependency-readiness-chip"
                                    class:dependency-readiness-ok={selectedAuthorRequirements.length > 0 &&
                                        authorRequirementWarningCount === 0 &&
                                        authorRequirementReviewCount === 0}
                                    class:dependency-readiness-warn={authorRequirementWarningCount > 0}
                                    class:dependency-readiness-review={authorRequirementReviewCount > 0 &&
                                        authorRequirementWarningCount === 0}
                                    title={authorRequirementReadinessText}
                                >
                                    <small>Author</small>
                                    <b>{selectedAuthorRequirements.length}</b>
                                    <span>{authorRequirementReadinessText}</span>
                                </span>
                                <span
                                    class="dependency-readiness-chip"
                                    class:dependency-readiness-ok={nestedDependencyTraversal?.status === "complete" &&
                                        nestedDependencyIssueCount === 0 &&
                                        nestedDependencyReviewCount === 0}
                                    class:dependency-readiness-warn={nestedDependencyIssueCount > 0}
                                    class:dependency-readiness-review={(nestedDependencyCheckPending ||
                                        nestedDependencyReviewCount > 0) &&
                                        nestedDependencyIssueCount === 0}
                                    title={nestedDependencyReadinessText}
                                >
                                    <small>Nested</small>
                                    <b>{resolvedNestedDependencies.length}</b>
                                    <span>{nestedDependencyReadinessText}</span>
                                </span>
                            </div>
                            {#if resolvedDependencies.length === 0}
                                {@render authorRequirementSectionBlock()}
                            {/if}
                            {#if nestedDependencySummary}
                                <span class="dependency-empty">{nestedDependencySummary}</span>
                            {/if}
                            {#if selectedDependencyMessage}
                                <span class="dependency-empty">{selectedDependencyMessage}</span>
                            {/if}
                            {#if resolvedDependencies.length === 0}
                                <span class="dependency-empty">
                                    {selectedDependencyMessage
                                        ? "Still review the author directions for manual requirements."
                                        : "No API-listed dependencies for the selected file. Still review the author directions for manual requirements."}
                                </span>
                            {:else}
                                {#each resolvedDependencies as dependency (`${dependency.id}:${dependency.mod_id ?? ""}:${dependency.file_id ?? ""}:${dependency.nexus_file_id ?? ""}`)}
                                    <div
                                        class="dependency-row"
                                        class:dependency-installed={dependency.status === "installed"}
                                        class:dependency-missing={dependency.status === "missing"}
                                        class:dependency-mismatch={dependency.status === "version-mismatch"}
                                        class:dependency-review={dependency.status === "review"}
                                    >
                                        <div class="dependency-head">
                                            <span>
                                                {dependency.candidates?.length && !dependency.selectedCandidate
                                                    ? "Choose a compatible dependency"
                                                    : dependency.mod_name}
                                            </span>
                                            <b>
                                                {dependency.status === "installed"
                                                    ? "Installed"
                                                    : dependency.status === "missing"
                                                      ? "Missing"
                                                      : dependency.status === "version-mismatch"
                                                        ? "Version"
                                                        : "Review"}
                                            </b>
                                        </div>
                                        <small>
                                            {dependency.file_name ?? dependency.group_name ?? "Candidate file"}
                                            {dependencyRequirementLabel(dependency)
                                                ? `· ${dependencyRequirementLabel(dependency)}`
                                                : ""}
                                        </small>
                                        <small>{dependencyStatusLabel(dependency)}</small>
                                        {@render dependencyAlternativesBlock(dependency)}
                                        <div class="dependency-actions">
                                            {#if dependency.mod_id && (!dependency.candidates || dependency.selectedCandidate)}
                                                <button
                                                    class="dependency-primary-action"
                                                    class:dependency-primary-warn={dependency.status === "missing" ||
                                                        dependency.status === "version-mismatch"}
                                                    title={dependencyPrimaryActionTitle(dependency)}
                                                    on:click={() => openDependencyDetails(dependency)}
                                                >
                                                    {dependencyPrimaryActionLabel(dependency)}
                                                </button>
                                                <button on:click={() => openDependencyPage(dependency)}>Nexus</button>
                                            {/if}
                                            {#if dependency.match}
                                                <button on:click={() => openDependencyLocation(dependency)}>
                                                    Open Folder
                                                </button>
                                            {/if}
                                        </div>
                                    </div>
                                {/each}
                            {/if}
                            {#if resolvedDependencies.length > 0}
                                {@render authorRequirementSectionBlock()}
                            {/if}
                            {#if resolvedNestedDependencies.length > 0}
                                <div class="dependency-nested-section">
                                    <span class="dependency-subtitle">Nested dependencies</span>
                                    {#each resolvedNestedDependencies as source (source.key)}
                                        <div
                                            class="dependency-row"
                                            class:dependency-installed={source.dependency.status === "installed"}
                                            class:dependency-missing={source.dependency.status === "missing"}
                                            class:dependency-mismatch={source.dependency.status === "version-mismatch"}
                                            class:dependency-review={source.dependency.status === "review"}
                                        >
                                            <div class="dependency-head">
                                                <span>
                                                    {source.dependency.candidates?.length &&
                                                    !source.dependency.selectedCandidate
                                                        ? "Choose a compatible dependency"
                                                        : source.dependency.mod_name}
                                                </span>
                                                <b>
                                                    {source.dependency.status === "installed"
                                                        ? "Installed"
                                                        : source.dependency.status === "missing"
                                                          ? "Missing"
                                                          : source.dependency.status === "version-mismatch"
                                                            ? "Version"
                                                            : "Review"}
                                                </b>
                                            </div>
                                            <small>From {source.parentName} · depth {source.depth}</small>
                                            <small>
                                                {source.dependency.file_name ??
                                                    source.dependency.group_name ??
                                                    "Candidate file"}
                                                {dependencyRequirementLabel(source.dependency)
                                                    ? `· ${dependencyRequirementLabel(source.dependency)}`
                                                    : ""}
                                            </small>
                                            <small>{nestedDependencyStatusLabel(source)}</small>
                                            {@render dependencyAlternativesBlock(source.dependency)}
                                            <div class="dependency-actions">
                                                {#if source.dependency.mod_id && (!source.dependency.candidates || source.dependency.selectedCandidate)}
                                                    <button
                                                        class="dependency-primary-action"
                                                        class:dependency-primary-warn={source.dependency.status ===
                                                            "missing" ||
                                                            source.dependency.status === "version-mismatch"}
                                                        title={dependencyPrimaryActionTitle(source.dependency)}
                                                        on:click={() => openDependencyDetails(source.dependency)}
                                                    >
                                                        {dependencyPrimaryActionLabel(source.dependency)}
                                                    </button>
                                                    <button on:click={() => openDependencyPage(source.dependency)}>
                                                        Nexus
                                                    </button>
                                                {/if}
                                                {#if source.dependency.match}
                                                    <button on:click={() => openDependencyLocation(source.dependency)}>
                                                        Open Folder
                                                    </button>
                                                {/if}
                                            </div>
                                        </div>
                                    {/each}
                                </div>
                            {/if}
                        </div>
                    {/snippet}

                    {#if detailDependenciesFirst}
                        {@render dependencyBoxBlock()}
                        {@render selectedFileNotesBlock()}
                    {:else}
                        {@render selectedFileNotesBlock()}
                        {@render dependencyBoxBlock()}
                    {/if}
                </div>
            </div>

            <div
                class="detail-footer"
                aria-label="Nexus deployment actions"
                tabindex="-1"
                bind:this={detailFooterElement}
            >
                <div class="detail-footer-copy">
                    <span class="detail-section-title">Deployment</span>
                    <small title={selectedInstallFileLabel}>{selectedInstallFileLabel}</small>
                </div>

                <details class="deployment-readiness">
                    <summary>Deployment checks <LucideChevronDown aria-hidden="true" /></summary>
                    <div class="deployment-checklist" aria-label="Deployment readiness checklist">
                        {#each deploymentChecklistItems as item (item.key)}
                            <button
                                type="button"
                                class="deployment-check-item"
                                class:deployment-check-ready={item.tone === "ready"}
                                class:deployment-check-review={item.tone === "review"}
                                class:deployment-check-blocked={item.tone === "blocked"}
                                title={item.detail}
                                on:click={() => scrollDetailSection(item.target)}
                            >
                                <small>{item.label}</small>
                                <b>{item.value}</b>
                            </button>
                        {/each}
                    </div>
                </details>

                <div class="detail-actions">
                    {#if selectedFileFooterReviewVisible}
                        <button
                            class="file-review-btn"
                            title={selectedFileFooterReviewTitle}
                            on:click={() => scrollDetailSection("files")}
                        >
                            Review File Choice
                        </button>
                    {/if}
                    {#if showDependencyFooterReview}
                        <button
                            class="dependency-review-btn"
                            title={dependencyFooterReviewTooltip}
                            on:click={() => scrollDetailSection("dependencies")}
                        >
                            {dependencyFooterReviewText}
                        </button>
                    {/if}
                    <button class="install" disabled={!selectedNexusFile} on:click={installSelectedFileWithVortex}>
                        {selectedInstallActionButtonLabel}
                    </button>
                    <button
                        class="track-btn"
                        disabled={activeNexusTrackId === selectedMod.mod_id}
                        on:click={toggleSelectedModTracking}
                    >
                        {activeNexusTrackId === selectedMod.mod_id
                            ? "Saving..."
                            : isNexusModTracked(selectedMod.mod_id)
                              ? "Tracked"
                              : "Track"}
                    </button>
                    {#if installedMatch(selectedMod)}
                        {#if isNexusModEndorsed(selectedMod.mod_id)}
                            <button class="endorsed-btn" disabled>Endorsed</button>
                        {:else}
                            <button
                                class="endorse-btn"
                                disabled={activeNexusEndorseId === selectedMod.mod_id}
                                on:click={endorseSelectedMod}
                            >
                                {activeNexusEndorseId === selectedMod.mod_id ? "Endorsing..." : "Endorse"}
                            </button>
                        {/if}
                    {/if}
                    {#if selectedInstallConflict}
                        <button
                            class="conflict-review-btn"
                            on:click={() => reviewLocalConflict(selectedInstallConflict)}
                        >
                            Review Conflict
                        </button>
                    {/if}
                    <button
                        class="inventory-refresh-btn"
                        disabled={isRefreshingInventory}
                        title="Rescan local and Vortex-managed mod inventory"
                        on:click={refreshLocalInventoryFromUi}
                    >
                        {isRefreshingInventory ? "Scanning..." : "Refresh Inventory"}
                    </button>
                    <button on:click={openSelectedModPage}>Open Page</button>
                </div>
            </div>
        </div>
    </div>
{/if}

<style>
    .nexus-page {
        --nexus-scroll-bottom-guard: 16px;
        --nexus-catalog-target-height: 360px;
        --nexus-scroller-target-height: 280px;
        --nexus-card-min-height: 148px;
        --nexus-thumb-width: 144px;
        box-sizing: border-box;
        color: #eef0f4;
        font-size: 14px;
        gap: 12px;
        height: 100%;
        justify-content: flex-start;
        min-height: 0;
        min-width: 0;
        overflow: hidden;
        text-align: left;
    }

    .nexus-page button,
    .detail-panel button {
        -webkit-mask-image: none;
        background: #20242c;
        border: 1px solid #343a45;
        border-radius: 7px;
        box-shadow: none;
        color: #d8dde6;
        font-family: inherit;
        font-size: 12px;
        font-weight: 550;
        letter-spacing: 0;
        line-height: 1.35;
        margin: 0;
        mask-image: none;
        min-height: 32px;
        min-width: 0;
        padding: 6px 10px;
        text-transform: none;
        transition:
            background 140ms ease,
            border-color 140ms ease,
            color 140ms ease;
    }

    .nexus-page button:not(:disabled):hover,
    .detail-panel button:not(:disabled):hover {
        background: #2a303a;
        border-color: #4b5360;
        color: #f5f6f8;
    }

    .nexus-page button:disabled,
    .detail-panel button:disabled {
        cursor: not-allowed;
        opacity: 0.48;
    }

    .nexus-page button:focus-visible,
    .detail-panel button:focus-visible,
    .account-menu > summary:focus-visible,
    .detail-page-menu > summary:focus-visible,
    .deployment-readiness > summary:focus-visible {
        outline: 2px solid #eeb66b;
        outline-offset: 3px;
    }

    .nexus-page .install,
    .nexus-page .button-row .vortex-install-btn,
    .detail-panel .detail-actions .install {
        background: #eeb66b;
        border-color: #eeb66b;
        color: #211b13;
        font-weight: 650;
    }

    .nexus-page .install:not(:disabled):hover,
    .nexus-page .button-row .vortex-install-btn:not(:disabled):hover,
    .detail-panel .detail-actions .install:not(:disabled):hover {
        background: #f6c583;
        border-color: #f6c583;
        color: #211b13;
    }

    .account-panel {
        align-items: center;
        box-sizing: border-box;
        display: flex;
        flex: 0 0 auto;
        gap: 16px;
        justify-content: space-between;
        min-width: 0;
        padding: 2px 0 10px;
        position: relative;
        text-align: left;
        width: 100%;
        z-index: 5;
    }

    .account-copy {
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .panel-title {
        color: #eef0f4;
        font-size: 18px;
        font-weight: 650;
        letter-spacing: -0.02em;
        line-height: 1.4;
    }

    .nexus-heading {
        align-items: center;
        display: flex;
        gap: 8px;
    }

    .nexus-heading :global(svg) {
        color: #eeb66b;
        height: 19px;
        width: 19px;
    }

    .panel-subtitle {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex-wrap: wrap;
        font-size: 12px;
        gap: 4px;
        line-height: 1.5;
    }

    .account-menu {
        flex: 0 0 auto;
    }

    .account-menu > summary,
    .detail-page-menu > summary,
    .deployment-readiness > summary {
        align-items: center;
        background: #20242c;
        border: 1px solid #343a45;
        border-radius: 7px;
        color: #c9d0db;
        cursor: pointer;
        display: flex;
        font-size: 12px;
        font-weight: 550;
        gap: 7px;
        line-height: 1.4;
        list-style: none;
        min-height: 32px;
        padding: 0 10px;
    }

    .account-menu > summary::-webkit-details-marker,
    .detail-page-menu > summary::-webkit-details-marker,
    .deployment-readiness > summary::-webkit-details-marker {
        display: none;
    }

    .account-menu[open] > summary,
    .detail-page-menu[open] > summary,
    .deployment-readiness[open] > summary {
        border-color: #806441;
        color: #eeb66b;
    }

    .account-menu summary :global(svg),
    .connect-row :global(svg),
    .refresh-btn :global(svg),
    .detail-page-menu summary :global(svg),
    .deployment-readiness summary :global(svg),
    .close-detail :global(svg) {
        flex: 0 0 auto;
        height: 14px;
        width: 14px;
    }

    .account-menu-content {
        background: #1b1f27;
        border: 1px solid #3a414d;
        border-radius: 10px;
        box-shadow: 0 16px 40px #0006;
        box-sizing: border-box;
        display: flex;
        flex-direction: column;
        gap: 16px;
        max-height: min(400px, calc(100vh - 330px));
        overflow-y: auto;
        padding: 18px;
        position: absolute;
        right: 0;
        top: calc(100% - 2px);
        width: min(720px, 100%);
    }

    .account-actions,
    .connect-row,
    .button-row,
    .catalog-toolbar,
    .catalog-mode-buttons,
    .view-buttons {
        align-items: center;
        display: flex;
        gap: 6px;
        min-width: 0;
    }

    .account-actions {
        flex-wrap: wrap;
        justify-content: flex-start;
    }

    .account-actions .uninstall {
        color: #efa6a2;
        margin-left: auto;
    }

    .nexus-enable input[type="checkbox"] {
        accent-color: #eeb66b;
        appearance: auto;
        flex: 0 0 auto;
        float: none;
        height: 14px;
        margin: 0;
        padding: 0;
        transform: none;
        width: 14px;
    }

    .nexus-enable input[type="checkbox"]::before {
        display: none;
    }

    .connect-column {
        align-items: flex-end;
        display: flex;
        flex: 0 1 360px;
        flex-direction: column;
        gap: 10px;
        min-width: 260px;
    }

    .connect-row {
        justify-content: flex-end;
        width: 100%;
    }

    .connect-row button {
        align-items: center;
        display: inline-flex;
        gap: 6px;
        justify-content: center;
        white-space: nowrap;
    }

    .manual-row {
        margin-top: 8px;
    }

    .manual-warning {
        color: #c6a77e;
        display: block;
        font-size: 11px;
        line-height: 1.5;
        margin-top: 7px;
    }

    .key-input {
        margin: 0;
        min-width: 0;
        text-align: left;
        width: 100%;
    }

    .rate-row {
        color: #9da6b6;
        display: grid;
        font-size: 11px;
        gap: 20px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        line-height: 1.5;
    }

    .rate-meter {
        display: grid;
        gap: 6px;
        min-width: 0;
    }

    .rate-meter > span {
        display: flex;
        gap: 10px;
        justify-content: space-between;
    }

    .rate-meter b {
        color: #c9d0db;
        font-weight: 550;
    }

    .rate-track {
        background: #303641;
        border-radius: 4px;
        height: 3px;
        overflow: hidden;
    }

    .rate-track span {
        background: #8db9a0;
        display: block;
        height: 100%;
        width: var(--rate-percent, 0%);
    }

    .rate-meter-warning .rate-track span {
        background: #eeb66b;
    }
    .rate-meter-low .rate-track span {
        background: #df8987;
    }

    .vortex-summary {
        border-top: 1px solid #303641;
        display: grid;
        gap: 8px;
        grid-template-columns: repeat(4, minmax(0, 1fr));
        padding-top: 12px;
    }

    .summary-card,
    .nexus-page button.summary-card {
        background: transparent;
        border: 1px solid transparent;
        border-radius: 7px;
        box-sizing: border-box;
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
        padding: 8px;
        text-align: left;
    }

    .nexus-page button.summary-card:hover,
    .nexus-page button.summary-card-selected {
        background: #282c34;
        border-color: #6e583d;
    }

    .summary-label,
    .summary-note {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 400;
        line-height: 1.4;
        overflow-wrap: anywhere;
    }

    .summary-value {
        color: #eef0f4;
        font-size: 15px;
        font-weight: 600;
        line-height: 1.4;
    }

    .premium-summary .summary-value,
    .supporter-summary .summary-value,
    .attention-summary .summary-value,
    .update-summary .summary-value,
    .conflict-summary .summary-value {
        color: #eeb66b;
    }
    .active-summary .summary-value {
        color: #9ccbb2;
    }

    .notice {
        background: #1b1f27;
        border: 1px solid #323844;
        border-radius: 8px;
        box-sizing: border-box;
        color: #aeb7c5;
        font-size: 12px;
        line-height: 1.5;
        padding: 10px 12px;
        text-align: left;
    }

    .live-status {
        color: #a6cbb6;
    }
    .warning {
        color: #eeb66b;
    }

    .request-error {
        align-items: center;
        border-color: #745d3f;
        display: flex;
        flex: 0 0 auto;
        flex-wrap: wrap;
        gap: 12px;
        margin: 8px 0;
        min-width: 0;
    }

    .catalog-request-error {
        margin: 0;
    }

    .request-error-copy {
        display: grid;
        flex: 1 1 220px;
        gap: 3px;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .request-error-copy strong {
        color: #eeb66b;
        font-size: 13px;
        font-weight: 600;
    }

    .request-error-copy span,
    .request-error-copy small {
        font-size: 12px;
        line-height: 1.5;
    }

    .request-error-copy small {
        color: #9da6b6;
        max-height: 54px;
        overflow-y: auto;
    }

    .request-error button {
        flex: 0 0 auto;
        max-width: 100%;
        white-space: normal;
    }

    .catalog-panel {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        gap: 10px;
        min-height: 0;
        min-width: 0;
    }

    .catalog-toolbar {
        flex: 0 0 auto;
        flex-wrap: wrap;
        gap: 10px;
        justify-content: space-between;
    }

    .catalog-mode-buttons {
        background: #101217;
        border: 1px solid #303641;
        border-radius: 8px;
        gap: 3px;
        padding: 3px;
    }

    .catalog-mode-buttons button {
        background: transparent;
        border-color: transparent;
        min-height: 30px;
        padding: 5px 12px;
        white-space: nowrap;
    }

    .nexus-page .catalog-mode-buttons .cat-btn-selected {
        background: #2e2a24;
        border-color: #6d583c;
        color: #f0be7a;
    }

    .view-buttons {
        flex: 1 1 auto;
        gap: 2px;
        justify-content: flex-end;
    }

    .nexus-page .view-buttons .cat-btn {
        background: transparent;
        border-color: transparent;
        border-radius: 6px;
        color: #9da6b6;
        padding: 6px 8px;
    }

    .nexus-page .view-buttons .cat-btn-selected {
        background: #272a30;
        color: #eeb66b;
    }

    .feed-hidden {
        visibility: hidden;
        pointer-events: none;
    }

    .refresh-btn {
        align-items: center;
        display: flex;
        gap: 6px;
        white-space: nowrap;
    }

    .api-note {
        align-items: center;
        background: transparent;
        border: 0;
        border-radius: 0;
        color: #8791a1;
        display: flex;
        flex: 0 0 auto;
        flex-wrap: wrap;
        font-size: 11px;
        gap: 3px 14px;
        justify-content: space-between;
        line-height: 1.45;
        padding: 0 2px;
    }

    .action-queue {
        display: grid;
        flex: 0 0 auto;
        gap: 6px;
        grid-template-columns: repeat(5, minmax(0, 1fr));
        min-width: 0;
    }

    .nexus-page .queue-chip {
        align-items: center;
        background: #171a21;
        border-color: #2c323d;
        display: flex;
        gap: 8px;
        min-height: 40px;
        padding: 7px 10px;
        text-align: left;
    }

    .queue-chip b {
        color: #aeb7c5;
        font-size: 15px;
        font-weight: 600;
        min-width: 14px;
    }

    .queue-chip > span {
        display: flex;
        flex-direction: column;
        gap: 2px;
        min-width: 0;
    }

    .queue-chip > span > span,
    .queue-chip small {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .queue-chip > span > span {
        color: #b8c0cd;
        font-size: 11px;
        font-weight: 500;
        line-height: 1.4;
    }

    .queue-chip small {
        color: #7f8999;
        font-size: 10px;
        font-weight: 400;
        line-height: 1.3;
    }

    .queue-chip-hot b,
    .queue-chip-selected b {
        color: #eeb66b;
    }
    .nexus-page .queue-chip-selected {
        border-color: #806441;
    }

    .action-queue-empty {
        align-items: center;
        color: #8791a1;
        display: flex;
        flex: 0 0 auto;
        font-size: 11px;
        gap: 10px;
        line-height: 1.5;
        min-width: 0;
        padding: 2px;
    }

    .action-queue-empty b {
        color: #a6cbb6;
        flex: 0 0 auto;
        font-weight: 550;
    }

    .action-queue-empty span {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .nexus-filter-row,
    .nexus-filter-row.compact-filter-row {
        display: grid;
        flex: 0 0 auto;
        gap: 7px;
        grid-template-columns: repeat(4, minmax(0, 1fr)) auto;
        min-width: 0;
        width: 100%;
    }

    .nexus-filter-row .key-input {
        grid-column: 1 / -1;
    }

    .nexus-filter-row select,
    .nexus-filter-row .key-input,
    .connect-row .key-input {
        background: #15181e;
        border: 1px solid #343a45;
        border-radius: 7px;
        box-sizing: border-box;
        color: #cad1dc;
        font-family: inherit;
        font-size: 12px;
        font-weight: 400;
        height: 34px;
        line-height: 1.4;
        max-width: none;
        min-width: 0;
        padding: 6px 9px;
        text-transform: none;
        width: 100%;
    }

    .nexus-filter-row select:disabled {
        cursor: not-allowed;
        opacity: 0.45;
    }

    .nexus-filter-row select:focus-visible,
    .nexus-filter-row .key-input:focus-visible {
        border-color: #eeb66b;
        outline: 1px solid #eeb66b;
    }

    .conflict-review {
        background: #211e1a;
        border: 1px solid #685438;
        border-radius: 8px;
        box-sizing: border-box;
        display: flex;
        flex: 0 1 auto;
        flex-direction: column;
        gap: 10px;
        max-height: 200px;
        min-height: 0;
        padding: 12px;
    }

    .conflict-review-head,
    .conflict-group-title,
    .conflict-entry {
        align-items: center;
        display: flex;
        gap: 12px;
        justify-content: space-between;
        min-width: 0;
    }

    .conflict-review-head p {
        color: #9da6b6;
        font-size: 12px;
        line-height: 1.5;
        margin: 4px 0 0;
    }

    .conflict-review-head .cat-btn {
        flex: 0 0 auto;
    }

    .conflict-group-list {
        display: flex;
        flex-direction: column;
        gap: 10px;
        min-height: 0;
        overflow-y: auto;
    }

    .conflict-group {
        border-top: 1px solid #39362f;
        display: grid;
        gap: 8px;
        padding: 8px 0 0;
    }

    .conflict-group-title span,
    .conflict-entry-main span {
        color: #d8dde6;
        font-size: 12px;
        font-weight: 550;
    }

    .conflict-group-title small,
    .conflict-entry small {
        color: #9da6b6;
        font-size: 11px;
    }

    .conflict-entry {
        border-top: 1px solid #ffffff0a;
        padding-top: 8px;
    }

    .conflict-entry-main {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .conflict-group-title span,
    .conflict-group-title small,
    .conflict-entry-main span,
    .conflict-entry-main small {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .conflict-entry-actions {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 8px;
    }

    .conflict-entry-actions span {
        color: #eeb66b;
        font-size: 11px;
    }

    .conflict-entry-actions .disable-action {
        color: #efa6a2;
    }

    .nexus-scroller {
        display: flex;
        flex: 1 1 0;
        flex-direction: column;
        gap: 10px;
        height: auto;
        min-height: 0;
        min-width: 0;
        overflow-x: hidden;
        overflow-y: auto;
        overscroll-behavior-y: contain;
        padding: 0 5px 16px 0;
        scroll-padding: 8px 0 16px;
        scrollbar-gutter: stable;
        scrollbar-width: thin;
    }

    .nexus-card {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 10px;
        box-sizing: border-box;
        display: grid;
        flex: 0 0 auto;
        gap: 16px;
        grid-template-columns: clamp(116px, 13vw, 164px) minmax(0, 1fr);
        min-height: 148px;
        overflow: hidden;
        padding: 14px;
        scroll-margin-top: 8px;
        transition:
            border-color 140ms ease,
            background 140ms ease;
    }

    .nexus-card:hover {
        background: #1a1e26;
        border-color: #454d5b;
    }

    .nexus-installed {
        border-left-color: #668f7a;
    }
    .nexus-conflict {
        border-left-color: #d2a161;
    }

    .thumbnail-frame {
        align-self: start;
        background: #101217;
        border-radius: 7px;
        height: 118px;
        min-width: 0;
        overflow: hidden;
        position: relative;
    }

    .nexus-page .thumbnail-button {
        background: transparent;
        border: 0;
        border-radius: 0;
        display: block;
        height: 100%;
        min-height: 0;
        padding: 0;
        width: 100%;
    }

    .nexus-img {
        background: #20242c;
        display: block;
        height: 100%;
        object-fit: cover;
        width: 100%;
    }

    .nexus-body {
        display: flex;
        flex-direction: column;
        gap: 7px;
        min-width: 0;
        text-align: left;
    }

    .card-head {
        align-items: flex-start;
        display: flex;
        gap: 10px;
        justify-content: space-between;
        min-width: 0;
    }

    .card-pills {
        display: flex;
        flex: 0 1 auto;
        flex-wrap: wrap;
        gap: 4px;
        justify-content: flex-end;
        max-width: 180px;
        min-width: 0;
    }

    .title-stack {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 4px;
        min-width: 0;
    }

    .nexus-page .title-button,
    .nexus-page .description-button {
        background: transparent;
        border: 0;
        border-radius: 3px;
        min-height: 0;
        padding: 0;
        text-align: left;
    }

    .nexus-page .title-button:hover,
    .nexus-page .description-button:hover {
        background: transparent;
    }

    .mod-title {
        color: #eef0f4;
        font-size: 15px;
        font-weight: 650;
        letter-spacing: -0.012em;
        line-height: 1.4;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .mod-byline {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex-wrap: wrap;
        font-size: 11px;
        font-weight: 400;
        gap: 4px;
        line-height: 1.4;
        overflow: hidden;
    }

    .description-content,
    .nexus-page .description-button {
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 2;
        color: #acb5c3;
        display: -webkit-box;
        font-size: 12px;
        font-weight: 400;
        line-clamp: 2;
        line-height: 1.55;
        margin: 0;
        overflow: hidden;
        overflow-wrap: anywhere;
    }

    .description-button {
        width: 100%;
    }

    .facts {
        color: #7f8999;
        display: flex;
        flex-wrap: wrap;
        font-size: 11px;
        gap: 3px 14px;
        line-height: 1.5;
        min-width: 0;
    }

    .facts span {
        max-width: 100%;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .facts b {
        color: #c5cdd9;
        font-weight: 500;
        margin-left: 3px;
    }

    .nexus-card-footer {
        align-items: center;
        display: flex;
        flex-wrap: wrap;
        gap: 8px;
        margin-top: 3px;
        min-width: 0;
    }

    .match-detail {
        color: #8f9aaa;
        flex: 1 1 160px;
        font-size: 11px;
        line-height: 1.4;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .nexus-enable {
        align-items: center;
        color: #a3c6b3;
        display: inline-flex;
        flex: 0 0 auto;
        font-size: 11px;
        gap: 6px;
        line-height: 1.5;
    }

    .nexus-enable:not(:has(input:checked)) {
        color: #aeb7c5;
    }
    .vortex-disabled {
        color: #9da6b6;
    }

    .source-pill {
        background: #252a33;
        border: 1px solid #363d49;
        border-radius: 5px;
        color: #aeb7c5;
        font-size: 10px;
        font-weight: 500;
        line-height: 1.4;
        max-width: 150px;
        overflow: hidden;
        padding: 3px 6px;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .source-native,
    .source-vortex {
        color: #b8c8d8;
    }
    .source-manual,
    .conflict-pill,
    .conflict-detail {
        color: #eeb66b;
    }
    .conflict-pill {
        border-color: #806441;
    }

    .button-row {
        flex: 1 1 100%;
        flex-wrap: wrap;
        gap: 6px;
        margin-left: 0;
    }

    .button-row button {
        white-space: nowrap;
    }
    .button-row .vortex-install-btn {
        order: -2;
    }
    .button-row .row-detail-btn {
        order: -1;
    }
    .button-row .track-btn,
    .button-row .endorse-btn {
        background: transparent;
        border-color: transparent;
        color: #9da6b6;
    }

    .button-row .preview-load-btn {
        color: #c7d4e3;
    }
    .button-row .conflict-review-btn,
    .detail-actions .conflict-review-btn,
    .detail-actions .dependency-review-btn,
    .detail-actions .file-review-btn {
        color: #eeb66b;
    }
    .button-row .endorsed-btn,
    .detail-actions .endorsed-btn {
        color: #a3c6b3;
    }

    .inventory-card {
        grid-template-columns: 60px minmax(0, 1fr);
        min-height: 134px;
    }

    .inventory-icon {
        align-items: center;
        background: #242a34;
        border: 1px solid #383f4c;
        border-radius: 8px;
        color: #a5afbd;
        display: flex;
        font-size: 13px;
        font-weight: 650;
        height: 60px;
        justify-content: center;
        letter-spacing: 0.02em;
    }

    .facts .update-state-update,
    .facts .update-state-review {
        color: #eeb66b;
    }
    .facts .update-state-current {
        color: #a3c6b3;
    }
    .facts .update-state-tracked {
        color: #c7d4e3;
    }

    .loading-line {
        align-items: center;
        color: #c6a77e;
        display: flex;
        font-size: 12px;
        gap: 8px;
        line-height: 1.5;
        min-height: 34px;
    }

    .loading-line.catalog-loading {
        flex: 0 0 auto;
    }

    .empty-nexus {
        flex: 0 0 auto;
    }

    .empty-nexus-panel {
        align-items: start;
        display: grid;
        gap: 12px;
        padding: 26px;
    }

    .empty-nexus-copy {
        display: grid;
        gap: 6px;
        min-width: 0;
    }

    .empty-nexus-copy > span {
        color: #eef0f4;
        font-size: 16px;
        font-weight: 600;
    }

    .empty-nexus-copy small {
        color: #9da6b6;
        font-size: 12px;
        line-height: 1.6;
    }

    .empty-nexus-chips {
        display: flex;
        flex-wrap: wrap;
        gap: 5px;
        min-width: 0;
    }

    .empty-nexus-chips span {
        background: #252a33;
        border: 1px solid #363d49;
        border-radius: 5px;
        color: #aeb7c5;
        font-size: 11px;
        line-height: 1.4;
        max-width: 100%;
        overflow-wrap: anywhere;
        padding: 4px 7px;
    }

    .empty-nexus-clear {
        justify-self: start;
    }

    .nexus-page.nexus-embedded-store-preview {
        gap: 8px;
    }

    .nexus-embedded-store-preview.nexus-session-connected .account-panel,
    .nexus-embedded-store-preview .catalog-toolbar,
    .nexus-embedded-store-preview .nexus-filter-row,
    .nexus-embedded-store-preview .action-queue-empty {
        display: none;
    }

    .nexus-embedded-store-preview.nexus-embedded-controls-expanded .catalog-toolbar {
        display: flex;
    }
    .nexus-embedded-store-preview.nexus-embedded-controls-expanded .nexus-filter-row {
        display: grid;
    }

    .nexus-embedded-store-preview .account-panel {
        align-items: flex-start;
        flex-direction: column;
        gap: 12px;
    }

    .nexus-embedded-store-preview .connect-column {
        align-items: flex-start;
        flex: 0 0 auto;
        min-width: 0;
        width: 100%;
    }

    .nexus-embedded-store-preview .connect-row {
        justify-content: flex-start;
    }
    .nexus-embedded-store-preview .catalog-panel {
        gap: 8px;
    }
    .nexus-embedded-store-preview .api-note {
        font-size: 10px;
    }

    .nexus-embedded-store-preview .nexus-card {
        gap: 12px;
        grid-template-columns: 120px minmax(0, 1fr);
        min-height: 126px;
        padding: 12px;
    }

    .nexus-embedded-store-preview .thumbnail-frame {
        height: 94px;
    }
    .nexus-embedded-store-preview .nexus-body {
        gap: 6px;
    }
    .nexus-embedded-store-preview .mod-title {
        font-size: 14px;
    }
    .nexus-embedded-store-preview .card-head {
        flex-wrap: wrap;
        gap: 5px;
    }
    .nexus-embedded-store-preview .card-pills {
        justify-content: flex-start;
        max-width: 100%;
    }
    .nexus-embedded-store-preview .facts,
    .nexus-embedded-store-preview .match-detail,
    .nexus-embedded-store-preview .nexus-enable,
    .nexus-embedded-store-preview .button-row .track-btn,
    .nexus-embedded-store-preview .button-row .endorse-btn,
    .nexus-embedded-store-preview .button-row .endorsed-btn {
        display: none;
    }

    .nexus-embedded-store-preview .button-row {
        gap: 5px;
    }
    .nexus-embedded-store-preview .button-row button {
        font-size: 11px;
        min-height: 30px;
        padding: 5px 8px;
    }

    .detail-backdrop {
        align-items: stretch;
        background: rgba(7, 9, 13, 0.72);
        display: flex;
        inset: 38px 0 0;
        justify-content: flex-end;
        padding: 12px 12px 12px 0;
        position: fixed;
        z-index: 40;
    }

    .detail-backdrop-dismiss {
        background: transparent;
        border: 0;
        box-shadow: none;
        cursor: default;
        height: auto;
        inset: 0;
        margin: 0;
        min-width: 0;
        padding: 0;
        position: absolute;
        width: auto;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .detail-panel {
        --detail-panel-height: calc(100vh - 62px);
        --detail-scroll-section-max: none;
        background: #101217;
        border: 1px solid #383e49;
        border-radius: 12px;
        box-shadow: -16px 0 60px #0006;
        box-sizing: border-box;
        color: #eef0f4;
        display: flex;
        flex-direction: column;
        font-size: 14px;
        gap: 0;
        height: 100%;
        max-height: 100%;
        max-width: 1120px;
        min-height: 0;
        overflow: hidden;
        padding: 0;
        position: relative;
        text-align: left;
        width: calc(100vw - 32px);
    }

    .thumbnail-nav {
        align-items: center;
        background: rgba(0, 0, 0, 0.54);
        border: 1px solid rgba(255, 255, 255, 0.12);
        bottom: 0.45em;
        box-sizing: border-box;
        display: flex;
        gap: 0.25em;
        left: 0.45em;
        max-width: calc(100% - 0.9em);
        padding: 0.2em;
        position: absolute;
        right: 0.45em;
    }

    .thumbnail-nav button,
    .thumbnail-count button {
        align-items: center;
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-shadow: none;
        color: #eef0f4;
        display: flex;
        flex: 0 0 1.9em;
        font-size: 11px;
        font-weight: 600;
        height: 1.9em;
        justify-content: center;
        margin: 0;
        min-height: 0;
        min-width: 0;
        padding: 0;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .thumbnail-count button {
        background: rgba(128, 219, 180, 0.12);
        border-color: rgba(128, 219, 180, 0.28);
    }

    .thumbnail-count button:hover,
    .thumbnail-count button:focus-visible {
        background: rgba(128, 219, 180, 0.2);
        border-color: rgba(128, 219, 180, 0.5);
    }

    .thumbnail-nav span {
        align-items: center;
        color: #c9d0db;
        display: flex;
        flex: 1 1 auto;
        font-size: 11px;
        font-weight: 600;
        gap: 0.25em;
        justify-content: center;
        min-width: 0;
        text-align: center;
        white-space: nowrap;
    }

    .category-source-badge {
        border: 1px solid rgba(128, 219, 180, 0.45);
        color: #9fdabf;
        flex: 0 0 auto;
        font-size: 12px;
        line-height: 1;
        padding: 0.14em 0.42em;
        text-transform: none;
    }

    .category-source-inferred {
        border-color: rgba(231, 190, 107, 0.52);
        color: #e7be6b;
    }

    .byline-divider {
        color: rgba(158, 176, 191, 0.62);
        flex: 0 0 auto;
    }

    .thumbnail-nav :global(.thumbnail-icon),
    .thumbnail-count :global(.thumbnail-icon) {
        display: block;
        flex: 0 0 auto;
        height: 1em;
        width: 1em;
    }

    .thumbnail-count {
        align-items: center;
        background: rgba(0, 0, 0, 0.56);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-sizing: border-box;
        color: #c9d0db;
        display: inline-flex;
        font-size: 11px;
        font-weight: 600;
        gap: 0.28em;
        left: 0.45em;
        max-width: calc(100% - 0.9em);
        min-height: 1.85em;
        overflow: hidden;
        padding: 0.2em 0.45em;
        position: absolute;
        pointer-events: auto;
        text-overflow: ellipsis;
        top: 0.45em;
        white-space: nowrap;
        z-index: 2;
    }

    .thumbnail-count-action {
        gap: 0.32em;
        padding: 0.2em;
    }

    .thumbnail-preview-fetch {
        padding: 0.18em;
    }

    .thumbnail-preview-fetch button {
        flex: 1 1 auto;
        gap: 0.28em;
        height: auto;
        justify-content: flex-start;
        min-height: 2.15em;
        padding: 0.24em 0.48em;
        width: 100%;
    }

    .thumbnail-preview-fetch button span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .thumbnail-preview-fetch button:disabled {
        cursor: progress;
        opacity: 0.82;
    }

    .thumbnail-count-label {
        align-items: center;
        display: inline-flex;
        gap: 0.28em;
        min-width: 0;
        padding: 0 0.16em;
    }

    .thumbnail-count-fallback {
        color: #aab3bd;
    }

    .detail-header {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 18px;
        justify-content: space-between;
        min-width: 0;
        padding: 20px 22px 14px;
        position: relative;
        z-index: 4;
    }

    .detail-section-nav {
        border-bottom: 1px solid #303641;
        display: grid;
        flex: 0 0 auto;
        gap: 5px;
        grid-template-columns: repeat(6, minmax(0, 1fr));
        min-width: 0;
        padding: 0 18px 12px;
    }

    .detail-section-nav button {
        align-items: flex-start;
        background: transparent;
        border-color: transparent;
        display: flex;
        flex-direction: column;
        gap: 4px;
        min-height: 44px;
        min-width: 0;
        padding: 6px 8px;
        text-align: left;
    }

    .detail-section-nav button:hover {
        background: #20242c;
        border-color: #3e4652;
    }

    .detail-section-nav span,
    .detail-section-nav b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-section-nav span {
        color: #88939e;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0;
        text-transform: none;
    }

    .detail-section-nav b {
        color: #dce4ea;
        font-size: 12px;
        font-weight: 600;
    }

    .detail-footer {
        align-items: center;
        background: #171a21;
        border-top: 1px solid #343a45;
        box-sizing: border-box;
        display: grid;
        flex: 0 0 auto;
        gap: 10px 16px;
        grid-template-columns: minmax(0, 1fr) auto;
        padding: 14px 20px;
        position: relative;
        z-index: 3;
    }

    .detail-footer-copy {
        display: flex;
        flex-direction: column;
        gap: 3px;
        min-width: 0;
    }

    .detail-footer-copy small {
        color: #aeb7c5;
        font-size: 12px;
        font-weight: 550;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .deployment-checklist {
        background: #20242c;
        border: 1px solid #414956;
        border-radius: 10px;
        bottom: calc(100% + 8px);
        box-shadow: 0 -12px 30px #0005;
        box-sizing: border-box;
        display: grid;
        gap: 8px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        max-height: min(360px, 50vh);
        min-width: 0;
        overflow-y: auto;
        padding: 12px;
        position: absolute;
        right: 0;
        width: min(420px, calc(100vw - 80px));
    }

    .deployment-check-item {
        background: #171a21;
        border: 1px solid #343a45;
        display: flex;
        flex-direction: column;
        gap: 6px;
        line-height: 1.4;
        min-height: 62px;
        min-width: 0;
        padding: 10px;
        text-align: left;
    }

    .deployment-check-item small,
    .deployment-check-item b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .deployment-check-item small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        letter-spacing: 0;
        text-transform: none;
    }

    .deployment-check-item b {
        color: #dce4ea;
        font-size: 11px;
        font-weight: 600;
    }

    .deployment-check-ready {
        border-color: rgba(98, 240, 155, 0.24);
    }

    .deployment-check-ready b {
        color: #9ccbb2;
    }

    .deployment-check-review {
        border-color: rgba(253, 198, 109, 0.34);
    }

    .deployment-check-review b {
        color: #eeb66b;
    }

    .deployment-check-blocked {
        border-color: rgba(253, 155, 157, 0.38);
    }

    .deployment-check-blocked b {
        color: #efa6a2;
    }

    .detail-actions {
        align-items: center;
        display: flex;
        flex-wrap: wrap;
        gap: 6px;
        grid-column: 1 / -1;
        justify-content: flex-start;
        min-width: 0;
    }

    .detail-actions button {
        flex: 0 0 auto;
        min-height: 34px;
        min-width: 0;
        padding: 7px 10px;
    }

    .detail-actions .install {
        min-width: 148px;
    }

    .detail-actions .inventory-refresh-btn {
        min-width: 0;
    }

    .detail-link-actions {
        background: #20242c;
        border: 1px solid #414956;
        border-radius: 10px;
        box-shadow: 0 12px 30px #0005;
        display: grid;
        gap: 6px;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        padding: 12px;
        position: absolute;
        right: 0;
        top: calc(100% + 8px);
        width: 300px;
    }

    .detail-link-heading {
        color: #9da6b6;
        font-size: 11px;
        grid-column: 1 / -1;
        line-height: 1.5;
        padding: 0 2px 3px;
    }

    .detail-link-actions button {
        align-items: start;
        display: flex;
        flex-direction: column;
        gap: 4px;
        line-height: 1.4;
        min-height: 52px;
        min-width: 0;
        padding: 8px;
        text-align: left;
    }

    .detail-link-actions button span,
    .detail-link-actions button small {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-link-actions button small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        text-transform: none;
    }

    .detail-title {
        display: flex;
        flex-direction: column;
        min-width: 0;
    }

    .detail-header-actions {
        align-items: center;
        display: flex;
        flex: 0 0 auto;
        gap: 7px;
    }

    .detail-header-actions button {
        margin: 0;
    }

    .back-detail {
        min-width: 5.5em;
    }

    .close-detail {
        align-items: center;
        color: #c9d0db;
        display: flex;
        gap: 6px;
        min-width: 0;
    }

    .detail-grid {
        display: grid;
        flex: 1 1 auto;
        gap: 22px;
        grid-template-columns: minmax(0, 1.05fr) minmax(340px, 1fr);
        min-height: 0;
        overflow: hidden;
        padding: 20px 22px;
    }

    .detail-main,
    .detail-side {
        display: flex;
        flex-direction: column;
        gap: 14px;
        min-height: 0;
        min-width: 0;
        overflow-y: auto;
        scrollbar-width: thin;
        padding-right: 0.2em;
    }

    .detail-facts {
        order: 1;
    }

    .file-picker {
        order: 2;
    }

    .selected-file-notes {
        order: 3;
    }

    .dependency-box {
        order: 4;
    }

    .detail-side-dependencies-first .dependency-box {
        order: 3;
    }

    .detail-side-dependencies-first .selected-file-notes {
        order: 4;
    }

    .install-plan {
        order: 5;
    }

    .detail-conflict-box {
        order: 7;
    }

    .detail-media-frame {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        flex: 0 0 auto;
        min-height: 180px;
        overflow: hidden;
        position: relative;
        width: 100%;
    }

    .detail-img {
        background: #171a21;
        display: block;
        height: clamp(180px, 24vh, 260px);
        object-fit: contain;
        width: 100%;
    }

    .detail-media-nav {
        align-items: center;
        background: rgba(0, 0, 0, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.14);
        bottom: 0.65em;
        box-sizing: border-box;
        display: flex;
        gap: 0.35em;
        left: 0.65em;
        max-width: min(17.5em, calc(100% - 1.3em));
        padding: 0.28em;
        position: absolute;
    }

    .detail-media-nav button {
        align-items: center;
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.14);
        box-shadow: none;
        color: #eef0f4;
        display: flex;
        flex: 0 0 2.15em;
        font-size: 12px;
        font-weight: 600;
        height: 2.15em;
        justify-content: center;
        margin: 0;
        min-height: 0;
        min-width: 0;
        padding: 0;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .detail-media-nav-single {
        max-width: min(8.25em, calc(100% - 1.3em));
    }

    .detail-media-nav span {
        align-items: center;
        color: #c9d0db;
        display: flex;
        flex: 1 1 auto;
        font-size: 11px;
        font-weight: 600;
        gap: 0.25em;
        justify-content: center;
        min-width: 4em;
        text-align: center;
        white-space: nowrap;
    }

    .detail-media-nav :global(.detail-media-icon) {
        display: block;
        flex: 0 0 auto;
        height: 1em;
        width: 1em;
    }

    .detail-media-strip {
        display: flex;
        flex: 0 0 auto;
        gap: 0.45em;
        min-height: 0;
        overflow-x: auto;
        overflow-y: hidden;
        padding: 0 0 0.15em;
        scrollbar-width: thin;
    }

    .detail-media-strip button {
        background: #20242c;
        border: 1px solid rgba(255, 255, 255, 0.13);
        box-shadow: none;
        box-sizing: border-box;
        display: block;
        flex: 0 0 clamp(82px, 8vw, 118px);
        height: clamp(44px, 6vh, 66px);
        margin: 0;
        min-height: 0;
        min-width: 0;
        overflow: hidden;
        padding: 0;
        position: relative;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .detail-media-strip button:hover,
    .detail-media-strip .detail-media-thumb-active {
        border-color: rgba(98, 240, 155, 0.72);
    }

    .detail-media-strip img {
        display: block;
        height: 100%;
        object-fit: cover;
        opacity: 0.78;
        width: 100%;
    }

    .detail-media-strip .detail-media-thumb-active img {
        opacity: 1;
    }

    .detail-media-strip span {
        background: rgba(0, 0, 0, 0.62);
        bottom: 0.25em;
        color: #eef0f4;
        font-size: 11px;
        font-weight: 600;
        line-height: 1;
        padding: 0.18em 0.35em;
        position: absolute;
        right: 0.25em;
    }

    .detail-text,
    .changelog-box,
    .changelog-compact-note,
    .file-picker,
    .selected-file-notes,
    .dependency-box,
    .detail-conflict-box,
    .install-plan,
    .detail-facts {
        background: #171a21;
        border: 1px solid #303641;
        border-radius: 9px;
        box-sizing: border-box;
        padding: 14px;
    }

    .detail-text {
        flex: 0 0 auto;
        max-height: none;
        min-height: 0;
        overflow: visible;
    }

    .detail-text-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .detail-text .nexus-rich-text,
    .changelog-row .nexus-rich-text {
        color: #b8c1ce;
        font-size: 0.9em;
        line-height: 1.6;
        margin: 0.55em 0 0;
        overflow-wrap: anywhere;
    }

    .nexus-rich-text::after {
        clear: both;
        content: "";
        display: block;
    }

    .nexus-rich-text :global(*) {
        box-sizing: border-box;
        max-width: 100%;
    }

    .nexus-rich-text :global(p) {
        margin: 0.55em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .nexus-rich-text :global(.nexus-rich-line-block) {
        border-left: 2px solid rgba(120, 217, 244, 0.18);
        color: #c6d0d9;
        line-height: 1.48;
        margin: 0.65em 0 0;
        max-width: 100%;
        overflow-wrap: anywhere;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-line-block-mono) {
        font-family: Consolas, "Courier New", monospace;
        font-size: 0.95em;
        overflow-x: auto;
        tab-size: 4;
        white-space: break-spaces;
    }

    .nexus-rich-text :global(p:first-child),
    .nexus-rich-text :global(ul:first-child),
    .nexus-rich-text :global(ol:first-child),
    .nexus-rich-text :global(blockquote:first-child),
    .nexus-rich-text :global(pre:first-child),
    .nexus-rich-text :global(.nexus-rich-line-block:first-child),
    .nexus-rich-text :global(.nexus-rich-table-wrap:first-child),
    .nexus-rich-text :global(.nexus-rich-definition-list:first-child),
    .nexus-rich-text :global(.nexus-rich-spoiler-block:first-child),
    .nexus-rich-text :global(.nexus-rich-box:first-child),
    .nexus-rich-text :global(.nexus-rich-rule:first-child) {
        margin-top: 0;
    }

    .nexus-rich-text :global(ul),
    .nexus-rich-text :global(ol) {
        margin: 0.65em 0 0;
        padding-left: 1.4em;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-circle) {
        list-style-type: circle;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-square) {
        list-style-type: square;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-none),
    .nexus-rich-text :global(ul.nexus-rich-list-dash),
    .nexus-rich-text :global(ul.nexus-rich-list-check) {
        list-style: none;
        padding-left: 0.95em;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li),
    .nexus-rich-text :global(ul.nexus-rich-list-check li) {
        position: relative;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li::before),
    .nexus-rich-text :global(ul.nexus-rich-list-check li::before) {
        color: #c7d4e3;
        font-weight: 600;
        left: -0.95em;
        position: absolute;
    }

    .nexus-rich-text :global(ul.nexus-rich-list-dash li::before) {
        content: "-";
    }

    .nexus-rich-text :global(ul.nexus-rich-list-check li::before) {
        content: "+";
    }

    .nexus-rich-text :global(li) {
        margin: 0.18em 0;
    }

    .nexus-rich-text :global(li > p:first-child) {
        display: inline;
        margin-top: 0;
    }

    .nexus-rich-text :global(li > p:first-child + ul),
    .nexus-rich-text :global(li > p:first-child + ol),
    .nexus-rich-text :global(li > p:first-child + .nexus-rich-table-wrap) {
        margin-top: 0.4em;
    }

    .nexus-rich-text :global(strong),
    .nexus-rich-text :global(.nexus-rich-heading) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-heading) {
        display: block;
        font-size: 1.05em;
        margin-top: 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-1) {
        font-size: 1.24em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-2) {
        font-size: 1.14em;
    }

    .nexus-rich-text :global(.nexus-rich-heading-4),
    .nexus-rich-text :global(.nexus-rich-heading-5),
    .nexus-rich-text :global(.nexus-rich-heading-6) {
        font-size: 0.98em;
    }

    .nexus-rich-text :global(a) {
        color: #c7d4e3;
        font-weight: 550;
        text-decoration: underline;
        text-decoration-color: rgba(120, 217, 244, 0.45);
        text-underline-offset: 0.18em;
    }

    .nexus-rich-text :global(blockquote) {
        border-left: 3px solid rgba(120, 217, 244, 0.35);
        color: #c9d0db;
        margin: 0.75em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.1em 0 0.1em 0.8em;
    }

    .nexus-rich-text :global(blockquote cite) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-style: normal;
        font-weight: 600;
        margin-bottom: 0.35em;
    }

    .nexus-rich-text :global(.nexus-rich-rule) {
        border: 0;
        border-top: 1px solid rgba(255, 255, 255, 0.16);
        margin: 0.85em 0 0;
    }

    .nexus-rich-text :global(code),
    .nexus-rich-text :global(pre) {
        background: rgba(0, 0, 0, 0.28);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #c9d0db;
        font-family: Consolas, "Courier New", monospace;
    }

    .nexus-rich-text :global(code) {
        padding: 0.08em 0.3em;
    }

    .nexus-rich-text :global(pre) {
        margin: 0.75em 0 0;
        overflow-x: auto;
        padding: 0.65em;
        white-space: pre-wrap;
    }

    .nexus-rich-text :global(pre[data-nexus-label])::before {
        color: #c7d4e3;
        content: attr(data-nexus-label);
        display: block;
        font-family: "Segoe UI", Arial, sans-serif;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.45em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-image) {
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-sizing: border-box;
        display: block;
        height: auto;
        margin: 0.75em 0 0;
        max-height: clamp(140px, 28vh, 320px);
        max-width: 100%;
        object-fit: contain;
    }

    .nexus-rich-text :global(.nexus-rich-image-left) {
        float: left;
        margin: 0.35em 0.9em 0.45em 0;
        max-width: min(46%, 18em);
    }

    .nexus-rich-text :global(.nexus-rich-image-right) {
        float: right;
        margin: 0.35em 0 0.45em 0.9em;
        max-width: min(46%, 18em);
    }

    .nexus-rich-text :global(.nexus-rich-image-center) {
        margin-left: auto;
        margin-right: auto;
    }

    .nexus-rich-text :global(.nexus-rich-align-center),
    .nexus-rich-text :global(.nexus-rich-align-left),
    .nexus-rich-text :global(.nexus-rich-align-right),
    .nexus-rich-text :global(.nexus-rich-align-justify) {
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-align-center) {
        text-align: center;
    }

    .nexus-rich-text :global(.nexus-rich-align-left) {
        text-align: left;
    }

    .nexus-rich-text :global(.nexus-rich-align-right) {
        text-align: right;
    }

    .nexus-rich-text :global(.nexus-rich-align-justify) {
        text-align: justify;
    }

    .nexus-rich-text :global(.nexus-rich-align-center .nexus-rich-image),
    .nexus-rich-text :global(.nexus-rich-align-right .nexus-rich-image) {
        display: inline-block;
    }

    .nexus-rich-text :global(.nexus-rich-indent),
    .nexus-rich-text :global(.nexus-rich-indent-inline) {
        border-left: 2px solid rgba(255, 255, 255, 0.1);
        display: block;
        margin-top: 0.65em;
        padding-left: 0.8em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-2) {
        margin-left: 0.85em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-3) {
        margin-left: 1.45em;
    }

    .nexus-rich-text :global(.nexus-rich-indent-4) {
        margin-left: 2em;
    }

    .nexus-rich-text :global(.nexus-rich-highlight),
    .nexus-rich-text :global(.nexus-rich-font[style*="background-color"]) {
        border-radius: 2px;
        box-decoration-break: clone;
        color: #101820;
        padding: 0.04em 0.2em;
    }

    .nexus-rich-text :global(.nexus-rich-font-mono) {
        font-family: Consolas, "Courier New", monospace;
        white-space: break-spaces;
    }

    .nexus-rich-text :global(.nexus-rich-font-serif) {
        font-family: Georgia, "Times New Roman", serif;
    }

    .nexus-rich-text :global(.nexus-rich-font-sans) {
        font-family: Arial, "Segoe UI", sans-serif;
    }

    .nexus-rich-text :global(.nexus-rich-abbr) {
        border-bottom: 1px dotted rgba(198, 208, 217, 0.55);
        cursor: help;
        text-decoration: none;
    }

    .nexus-rich-text :global(.nexus-rich-cite) {
        color: #9fb1bf;
        font-style: italic;
    }

    .nexus-rich-text :global(.nexus-rich-float) {
        box-sizing: border-box;
        display: block;
        max-width: min(48%, 20em);
    }

    .nexus-rich-text :global(.nexus-rich-float-left) {
        float: left;
        margin: 0.25em 0.9em 0.55em 0;
    }

    .nexus-rich-text :global(.nexus-rich-float-right) {
        float: right;
        margin: 0.25em 0 0.55em 0.9em;
    }

    .nexus-rich-text :global(.nexus-rich-float-center) {
        margin: 0.65em auto 0;
        max-width: 100%;
    }

    .nexus-rich-text :global(.nexus-rich-clear) {
        clear: both;
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-size-small) {
        font-size: 0.86em;
    }

    .nexus-rich-text :global(.nexus-rich-size-tiny) {
        color: #9aaab6;
        font-size: 12px;
    }

    .nexus-rich-text :global(.nexus-rich-size-medium) {
        font-size: 1em;
    }

    .nexus-rich-text :global(.nexus-rich-size-large) {
        color: #eef0f4;
        font-size: 1.12em;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-size-xlarge) {
        color: #eef0f4;
        display: inline-block;
        font-size: 1.28em;
        font-weight: 600;
        line-height: 1.16;
        margin-top: 0.1em;
    }

    .nexus-rich-text :global(.nexus-rich-caption) {
        color: #8fa3b5;
        display: block;
        font-size: 12px;
        font-style: italic;
        margin-top: 0.35em;
        text-align: center;
    }

    .nexus-rich-text :global(.nexus-rich-anchor-ref) {
        color: #9fb1bf;
        font-weight: 550;
    }

    .nexus-rich-text :global(.nexus-rich-anchor:empty) {
        display: inline-block;
        height: 0;
        overflow: hidden;
        width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-anchor:not(:empty)) {
        color: #9fb1bf;
        font-weight: 550;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler) {
        background: rgba(255, 255, 255, 0.08);
        border: 1px solid rgba(255, 255, 255, 0.12);
        color: #c9d0db;
        padding: 0.05em 0.3em;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler b) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler-block) {
        background: rgba(255, 255, 255, 0.05);
        border: 1px solid rgba(255, 255, 255, 0.12);
        margin: 0.75em 0 0;
        padding: 0.65em 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure-details) {
        border-left: 3px solid rgba(120, 217, 244, 0.3);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure-spoiler) {
        border-left: 3px solid rgba(253, 198, 109, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure) {
        padding: 0;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary) {
        align-items: center;
        color: #eef0f4;
        cursor: pointer;
        display: flex;
        font-size: 12px;
        font-weight: 600;
        gap: 0.45em;
        list-style: none;
        min-height: 2.35em;
        padding: 0.55em 0.7em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary::-webkit-details-marker) {
        display: none;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary::before) {
        border-color: transparent transparent transparent currentColor;
        border-style: solid;
        border-width: 0.32em 0 0.32em 0.48em;
        content: "";
        flex: 0 0 auto;
        transform-origin: 35% 50%;
        transition: transform 120ms ease;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure[open] > summary::before) {
        transform: rotate(90deg);
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > summary:focus-visible) {
        outline: 2px solid rgba(120, 217, 244, 0.55);
        outline-offset: -2px;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > div) {
        border-top: 1px solid rgba(255, 255, 255, 0.08);
        padding: 0 0.75em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-disclosure > div > :first-child) {
        margin-top: 0.55em;
    }

    .nexus-rich-text :global(.nexus-rich-spoiler-block > span) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.35em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-columns) {
        clear: both;
        display: grid;
        gap: 0.7em;
        grid-template-columns: repeat(auto-fit, minmax(min(13em, 100%), 1fr));
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-columns > div) {
        min-width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-columns-inline) {
        display: block;
    }

    .nexus-rich-text :global(.nexus-rich-tabs) {
        display: grid;
        gap: 0.55em;
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-tabs section) {
        border-left: 2px solid rgba(120, 217, 244, 0.24);
        min-width: 0;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-tabs section > b) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        margin-bottom: 0.25em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-callout) {
        background: rgba(120, 217, 244, 0.06);
        border: 1px solid rgba(120, 217, 244, 0.18);
        border-left-width: 3px;
        margin: 0.8em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.6em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-callout > span),
    .nexus-rich-text :global(.nexus-rich-callout-inline > b) {
        color: #eef0f4;
        font-size: 12px;
        font-weight: 600;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-callout-warning),
    .nexus-rich-text :global(.nexus-rich-callout-important) {
        background: rgba(253, 198, 109, 0.07);
        border-color: rgba(253, 198, 109, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-callout-tip) {
        background: rgba(98, 240, 155, 0.06);
        border-color: rgba(98, 240, 155, 0.22);
    }

    .nexus-rich-text :global(.nexus-rich-box) {
        background: rgba(15, 18, 20, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.13);
        border-left: 3px solid rgba(198, 208, 217, 0.24);
        margin: 0.8em 0 0;
        min-width: 0;
        overflow-wrap: anywhere;
        padding: 0.65em 0.75em;
    }

    .nexus-rich-text :global(.nexus-rich-box > span),
    .nexus-rich-text :global(.nexus-rich-box-inline > b) {
        color: #eef0f4;
        display: block;
        font-size: 12px;
        font-weight: 600;
        margin-bottom: 0.25em;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-box-success) {
        background: rgba(98, 240, 155, 0.06);
        border-color: rgba(98, 240, 155, 0.22);
    }

    .nexus-rich-text :global(.nexus-rich-box-danger),
    .nexus-rich-text :global(.nexus-rich-box-error) {
        background: rgba(253, 126, 126, 0.07);
        border-color: rgba(253, 126, 126, 0.28);
    }

    .nexus-rich-text :global(.nexus-rich-box-notice),
    .nexus-rich-text :global(.nexus-rich-box-panel),
    .nexus-rich-text :global(.nexus-rich-box-fieldset) {
        background: rgba(120, 217, 244, 0.05);
        border-color: rgba(120, 217, 244, 0.18);
    }

    .nexus-rich-text :global(.nexus-rich-box-inline) {
        background: rgba(15, 18, 20, 0.58);
        border: 1px solid rgba(255, 255, 255, 0.13);
        color: #c9d0db;
        display: inline-block;
        margin-top: 0.25em;
        padding: 0.35em 0.5em;
    }

    .nexus-rich-text :global(.nexus-rich-media-link) {
        display: inline-flex;
        margin-top: 0.2em;
    }

    .nexus-rich-text :global(.nexus-rich-media-block) {
        align-items: flex-start;
        background: rgba(120, 217, 244, 0.055);
        border: 1px solid rgba(120, 217, 244, 0.18);
        border-left-width: 3px;
        display: flex;
        flex-wrap: wrap;
        gap: 0.25em 0.65em;
        margin: 0.8em 0 0;
        min-width: 0;
        padding: 0.6em 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-media-block > span) {
        color: #eef0f4;
        flex: 0 0 auto;
        font-size: 12px;
        font-weight: 600;
        text-transform: none;
    }

    .nexus-rich-text :global(.nexus-rich-media-block > a) {
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .nexus-rich-text :global(.nexus-rich-table-wrap) {
        margin: 0.8em 0 0;
        max-width: 100%;
        overflow-x: auto;
    }

    .nexus-rich-text :global(.nexus-rich-table) {
        border-collapse: collapse;
        color: #c6d0d9;
        font-size: 0.95em;
        min-width: min(32em, 100%);
        width: 100%;
    }

    .nexus-rich-text :global(.nexus-rich-table th),
    .nexus-rich-text :global(.nexus-rich-table td) {
        border: 1px solid rgba(255, 255, 255, 0.13);
        overflow-wrap: anywhere;
        padding: 0.45em 0.55em;
        text-align: left;
        vertical-align: top;
        word-break: break-word;
    }

    .nexus-rich-text :global(.nexus-rich-table th) {
        background: rgba(120, 217, 244, 0.08);
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-table td p),
    .nexus-rich-text :global(.nexus-rich-table th p) {
        margin-top: 0.35em;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list) {
        display: grid;
        gap: 0.55em;
        margin: 0.8em 0 0;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list > div) {
        border-left: 2px solid rgba(120, 217, 244, 0.2);
        display: grid;
        gap: 0.22em;
        min-width: 0;
        padding-left: 0.7em;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dt) {
        color: #eef0f4;
        font-weight: 600;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dd) {
        color: #c6d0d9;
        margin: 0;
        min-width: 0;
    }

    .nexus-rich-text :global(.nexus-rich-definition-list dd p:first-child) {
        margin-top: 0;
    }

    .description-toggle {
        background: rgba(120, 217, 244, 0.08);
        border: 1px solid rgba(120, 217, 244, 0.22);
        box-shadow: none;
        color: #c7d4e3;
        font-size: 12px;
        font-weight: 600;
        flex: 0 0 auto;
        margin: 0;
        min-height: 2.25em;
        min-width: 7em;
        padding: 0.35em 0.7em;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .description-toggle:hover {
        background: rgba(120, 217, 244, 0.14);
    }

    .detail-section-title {
        color: #e1e5ed;
        font-size: 13px;
        font-weight: 600;
        letter-spacing: 0;
        line-height: 1.5;
    }

    .detail-facts {
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.45em;
        grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .detail-facts b {
        color: #e4e4e4;
    }

    .install-plan {
        flex: 0 0 auto;
    }

    .install-plan-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .install-plan-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .install-plan-ready .install-plan-head b {
        color: #9ccbb2;
    }

    .install-plan-review .install-plan-head b {
        color: #eeb66b;
    }

    .install-plan-blocked .install-plan-head b {
        color: #efa6a2;
    }

    .install-placement-control {
        align-items: center;
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.5em;
        grid-template-columns: minmax(5.5em, 0.35fr) minmax(0, 1fr);
        margin-top: 0.55em;
        min-width: 0;
    }

    .install-placement-control span {
        font-weight: 600;
        text-transform: none;
    }

    .install-placement-control select {
        margin: 0;
        min-width: 0;
        width: 100%;
    }

    .install-plan-facts {
        color: #9da6b6;
        display: grid;
        font-size: 12px;
        gap: 0.35em 0.75em;
        grid-template-columns: repeat(2, minmax(0, 1fr));
        margin-top: 0.55em;
    }

    .install-plan-facts span,
    .install-plan-facts b {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .install-plan-facts b {
        color: #c9d0db;
        display: block;
        font-weight: 550;
    }

    .install-plan-file-fact {
        grid-column: 1 / -1;
    }

    .install-plan-file-fact b {
        overflow-wrap: anywhere;
        white-space: normal;
    }

    .install-plan-notes {
        display: flex;
        flex-direction: column;
        gap: 0.18em;
        margin-top: 0.55em;
    }

    .install-plan-notes span {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .install-plan-ready .install-plan-notes span {
        color: #98d9af;
    }

    .author-instructions {
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        display: flex;
        flex-direction: column;
        gap: 0.45em;
        margin-top: 0.65em;
        padding-top: 0.55em;
    }

    .author-instructions-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .author-instructions-head b {
        background: rgba(120, 217, 244, 0.08);
        border: 1px solid rgba(120, 217, 244, 0.22);
        color: #bdeefa;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .author-instruction-list {
        display: grid;
        gap: 0.38em;
        max-height: clamp(9em, 18vh, 14em);
        min-height: 0;
        overflow-y: auto;
    }

    .author-instruction-row {
        background: rgba(255, 255, 255, 0.035);
        border: 1px solid rgba(120, 217, 244, 0.16);
        box-shadow: none;
        display: grid;
        gap: 0.18em;
        line-height: 1.24;
        margin: 0;
        min-width: 0;
        padding: 0.48em 0.58em;
        text-align: left;
        text-transform: none;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .author-instruction-row small {
        color: #9da6b6;
        font-size: 11px;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        text-transform: none;
        white-space: nowrap;
    }

    .author-instruction-row span {
        color: #dce4ea;
        font-size: 12px;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-instruction-row p {
        color: #aeb9c2;
        font-size: 11px;
        font-weight: 500;
        margin: 0;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-instruction-warning {
        border-color: rgba(253, 198, 109, 0.35);
    }

    .author-instruction-requirement {
        border-color: rgba(98, 240, 155, 0.22);
    }

    .selected-file-notes {
        display: flex;
        flex: 0 0 auto;
        flex-direction: column;
        gap: 0.45em;
        max-height: clamp(170px, 26vh, 320px);
        min-height: 0;
        overflow-y: auto;
    }

    .selected-file-notes-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .selected-file-notes-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #b9d7df;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        max-width: 9em;
        overflow: hidden;
        padding: 0.2em 0.5em;
        text-overflow: ellipsis;
        text-transform: none;
        white-space: nowrap;
    }

    .selected-file-notes-subtitle {
        color: #9aa5af;
        display: block;
        font-size: 12px;
        font-weight: 550;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .selected-file-rich-text {
        color: #b8c1ce;
        font-size: 12px;
        line-height: 1.38;
        margin: 0;
        overflow-wrap: anywhere;
    }

    .selected-file-changelog {
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        margin-top: 0.15em;
        padding-top: 0.45em;
    }

    .selected-file-changelog > span {
        color: #eef0f4;
        display: block;
        font-size: 11px;
        font-weight: 600;
        margin-bottom: 0.35em;
        text-transform: none;
    }

    .detail-conflict-box {
        border-color: rgba(253, 198, 109, 0.28);
        flex: 0 0 auto;
        max-height: clamp(135px, 20vh, 230px);
        min-height: 0;
        overflow: hidden;
    }

    .detail-conflict-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .detail-conflict-head > div {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        gap: 0.16em;
        min-width: 0;
    }

    .detail-conflict-head small {
        color: #9aa5af;
        font-size: 11px;
        font-weight: 500;
        line-height: 1.22;
    }

    .detail-conflict-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #eeb66b;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.5em;
        text-transform: none;
    }

    .detail-conflict-note {
        color: #9aa5af;
        display: block;
        font-size: 12px;
        font-weight: 500;
        margin-top: 0.45em;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .detail-conflict-list {
        display: flex;
        flex-direction: column;
        gap: 0.45em;
        margin-top: 0.5em;
        max-height: calc(clamp(135px, 20vh, 230px) - 4.5em);
        min-height: 0;
        overflow-y: auto;
        padding-right: 0.2em;
    }

    .detail-conflict-box .conflict-entry {
        align-items: stretch;
        flex-direction: column;
        gap: 0.45em;
    }

    .detail-conflict-box .conflict-entry-actions {
        flex-wrap: wrap;
        width: 100%;
    }

    .detail-conflict-box .conflict-entry-actions span {
        flex: 1 1 4.5em;
        max-width: none;
    }

    .detail-conflict-box .conflict-entry-actions button {
        flex: 1 1 8em;
        min-width: 0;
    }

    .file-picker,
    .dependency-box {
        display: flex;
        flex-direction: column;
        flex: 1 1 15em;
        gap: 0.45em;
        max-height: var(--detail-scroll-section-max);
        min-height: clamp(15em, 28vh, 22em);
        overflow-y: auto;
    }

    .dependency-box-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .dependency-box-head button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-height: 2.15em;
        min-width: 8.4em;
        padding: 0.35em 0.55em;
    }

    .dependency-box-head button:disabled {
        cursor: default;
        opacity: 0.52;
    }

    .file-picker-head {
        align-items: center;
        display: flex;
        gap: 0.65em;
        justify-content: space-between;
        min-width: 0;
    }

    .file-picker-head .detail-section-title {
        min-width: 0;
    }

    .use-recommended-file-btn {
        color: #9ccbb2;
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-height: 2.15em;
        min-width: 9.2em;
        padding: 0.35em 0.55em;
    }

    .dependency-readiness-grid,
    .file-readiness-grid {
        display: grid;
        gap: 0.45em;
        grid-template-columns: repeat(auto-fit, minmax(8.4em, 1fr));
    }

    .file-filter-row {
        display: grid;
        gap: 0.35em;
        grid-template-columns: repeat(4, minmax(0, 1fr));
    }

    .file-filter-row button {
        -webkit-mask-image: none;
        align-items: center;
        background: rgba(18, 18, 18, 0.78);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-shadow: none;
        color: #9fb0bf;
        display: inline-flex;
        font-size: 11px;
        font-weight: 600;
        justify-content: center;
        margin: 0;
        mask-image: none;
        min-height: 2.2em;
        min-width: 0;
        padding: 0.28em 0.45em;
        text-transform: none;
        white-space: nowrap;
    }

    .file-filter-row button:disabled {
        cursor: default;
        opacity: 0.42;
    }

    .file-filter-row button:not(:disabled):hover,
    .file-filter-row .file-filter-selected {
        border-color: rgba(98, 240, 155, 0.42);
        color: #9ccbb2;
    }

    .file-filter-row b {
        color: inherit;
        font-size: 0.96em;
        margin-left: 0.35em;
    }

    .dependency-readiness-chip,
    .file-readiness-chip {
        align-content: start;
        background: rgba(255, 255, 255, 0.045);
        border: 1px solid rgba(255, 255, 255, 0.11);
        box-sizing: border-box;
        display: grid;
        gap: 0.16em;
        grid-template-columns: auto minmax(0, 1fr);
        min-height: 5.1em;
        min-width: 0;
        padding: 0.45em 0.5em;
    }

    .dependency-readiness-chip small,
    .file-readiness-chip small {
        color: #88939e;
        font-size: 11px;
        font-weight: 600;
        grid-column: 1 / -1;
        letter-spacing: 0;
        text-transform: none;
    }

    .dependency-readiness-chip b,
    .file-readiness-chip b {
        color: #dce4ea;
        font-size: 1.05em;
        line-height: 1.05;
    }

    .dependency-readiness-chip span,
    .file-readiness-chip span {
        align-self: center;
        color: #a8b2bc;
        font-size: 11px;
        font-weight: 550;
        grid-column: 1 / -1;
        line-height: 1.25;
        min-width: 0;
        overflow-wrap: anywhere;
        white-space: normal;
    }

    .dependency-readiness-ok,
    .file-readiness-ok {
        border-color: rgba(98, 240, 155, 0.34);
    }

    .dependency-readiness-ok b,
    .dependency-readiness-ok small,
    .file-readiness-ok b,
    .file-readiness-ok small {
        color: #9ccbb2;
    }

    .dependency-readiness-warn,
    .file-readiness-warn {
        border-color: rgba(253, 198, 109, 0.42);
    }

    .dependency-readiness-warn b,
    .dependency-readiness-warn small,
    .file-readiness-warn b,
    .file-readiness-warn small {
        color: #eeb66b;
    }

    .dependency-readiness-review,
    .file-readiness-review {
        border-color: rgba(120, 217, 244, 0.34);
    }

    .dependency-readiness-review b,
    .dependency-readiness-review small,
    .file-readiness-review b,
    .file-readiness-review small {
        color: #c7d4e3;
    }

    .changelog-box {
        flex: 1 1 10em;
        max-height: clamp(180px, 28vh, 340px);
        min-height: 8.5em;
        overflow-y: auto;
    }

    .changelog-compact-note {
        align-items: center;
        color: #9da6b6;
        display: flex;
        flex: 0 0 auto;
        gap: 0.65em;
        justify-content: space-between;
        min-height: 2.7em;
    }

    .changelog-compact-note .dependency-empty {
        margin: 0;
        text-align: right;
    }

    .changelog-row {
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        padding: 0.55em 0;
    }

    .changelog-row span {
        color: #c7d4e3;
        font-size: 12px;
        font-weight: 600;
    }

    .changelog-row .nexus-rich-text {
        color: #b8c1ce;
        font-size: 12px;
        line-height: 1.35;
        margin: 0.3em 0 0;
    }

    .file-row-list {
        display: grid;
        gap: 0.45em;
        grid-template-columns: repeat(auto-fit, minmax(min(100%, 16.75em), 1fr));
        min-width: 0;
    }

    .file-row {
        background: rgba(44, 44, 44, 0.9);
        border: 1px solid rgba(255, 255, 255, 0.12);
        box-shadow: none;
        display: flex;
        flex-direction: column;
        gap: 0.16em;
        margin: 0;
        min-height: 3.8em;
        padding: 0.48em 0.6em;
        text-align: left;
        width: 100%;
        -webkit-mask-image: none;
        mask-image: none;
    }

    .file-row-selected {
        border-color: rgba(98, 240, 155, 0.7);
        color: #9ccbb2;
    }

    .file-row-recommended:not(.file-row-selected) {
        border-color: rgba(98, 240, 155, 0.35);
    }

    .file-row-review:not(.file-row-selected) {
        border-color: rgba(253, 198, 109, 0.35);
    }

    .file-row-head {
        align-items: center;
        display: flex;
        gap: 0.6em;
        justify-content: space-between;
        min-width: 0;
    }

    .file-row-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.12);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.2em 0.45em;
        text-transform: none;
    }

    .file-row-recommended .file-row-head b {
        color: #9ccbb2;
    }

    .file-row-review .file-row-head b {
        color: #eeb66b;
    }

    .file-name {
        color: #eef0f4;
        display: -webkit-box;
        font-weight: 600;
        line-height: 1.18;
        min-width: 0;
        overflow: hidden;
        overflow-wrap: anywhere;
        text-overflow: ellipsis;
        white-space: normal;
        line-clamp: 2;
        -webkit-box-orient: vertical;
        -webkit-line-clamp: 2;
    }

    .file-meta,
    .dependency-empty,
    .dependency-row small {
        color: #9aa5af;
        font-size: 12px;
        font-weight: 500;
    }

    .dependency-row {
        border-bottom: 1px solid rgba(255, 255, 255, 0.08);
        display: flex;
        flex-direction: column;
        gap: 0.15em;
        padding: 0.55em 0;
    }

    .dependency-nested-section {
        border-top: 1px solid rgba(255, 255, 255, 0.11);
        display: flex;
        flex-direction: column;
        gap: 0.1em;
        margin-top: 0.25em;
        padding-top: 0.45em;
    }

    .dependency-subtitle {
        color: #d4d9df;
        font-size: 11px;
        font-weight: 600;
        text-transform: none;
    }

    .author-requirement-section {
        border-top: 1px solid rgba(120, 217, 244, 0.14);
        display: flex;
        flex-direction: column;
        gap: 0.35em;
        margin-top: 0.3em;
        padding-top: 0.5em;
    }

    .author-requirement-row {
        align-items: center;
        background: rgba(120, 217, 244, 0.05);
        border: 1px solid rgba(120, 217, 244, 0.12);
        display: flex;
        gap: 0.55em;
        justify-content: space-between;
        min-width: 0;
        padding: 0.45em 0.55em;
    }

    .author-requirement-detected {
        background: rgba(98, 240, 155, 0.055);
        border-color: rgba(98, 240, 155, 0.2);
    }

    .author-requirement-warning {
        background: rgba(253, 198, 109, 0.06);
        border-color: rgba(253, 198, 109, 0.24);
    }

    .author-requirement-main {
        display: flex;
        flex: 1 1 auto;
        flex-direction: column;
        min-width: 0;
    }

    .author-requirement-main span {
        color: #c7d4e3;
        font-size: 0.84em;
        font-weight: 600;
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .author-requirement-main small {
        color: #9aa5af;
        font-size: 11px;
        font-weight: 500;
    }

    .author-requirement-main .author-requirement-excerpt {
        color: #b9c6cf;
        font-size: 11px;
        font-style: italic;
        line-height: 1.25;
    }

    .author-requirement-detected .author-requirement-main span,
    .author-requirement-detected .author-requirement-main small {
        color: #9edeb9;
    }

    .author-requirement-warning .author-requirement-main span,
    .author-requirement-warning .author-requirement-main small {
        color: #f1cf92;
    }

    .author-requirement-row button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-height: 2.1em;
        min-width: 5.8em;
        padding: 0.3em 0.5em;
    }

    .dependency-row span {
        color: #eeb66b;
        font-weight: 600;
    }

    .dependency-head {
        align-items: flex-start;
        display: flex;
        gap: 0.55em;
        justify-content: space-between;
        min-width: 0;
    }

    .dependency-head span {
        min-width: 0;
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
    }

    .dependency-head b {
        background: rgba(255, 255, 255, 0.06);
        border: 1px solid rgba(255, 255, 255, 0.1);
        color: #aeb7c5;
        flex: 0 0 auto;
        font-size: 11px;
        font-weight: 600;
        padding: 0.18em 0.45em;
        text-transform: none;
    }

    .dependency-installed .dependency-head span,
    .dependency-installed .dependency-head b {
        color: #9ccbb2;
    }

    .dependency-missing .dependency-head span,
    .dependency-missing .dependency-head b,
    .dependency-mismatch .dependency-head span,
    .dependency-mismatch .dependency-head b {
        color: #eeb66b;
    }

    .dependency-review .dependency-head span,
    .dependency-review .dependency-head b {
        color: #c7d4e3;
    }

    .dependency-actions {
        display: flex;
        flex-wrap: wrap;
        gap: 0.35em;
        margin-top: 0.25em;
    }

    .dependency-alternatives summary {
        color: #c7d4e3;
        cursor: pointer;
        font-size: 0.85em;
        padding: 0.4em 0;
    }

    .dependency-alternative {
        align-items: center;
        border-top: 1px solid rgba(255, 255, 255, 0.1);
        display: flex;
        gap: 0.6em;
        padding: 0.5em 0;
    }

    .dependency-alternative span {
        color: #aeb7c5;
        flex: 1;
        font-size: 0.85em;
        font-weight: 400;
        min-width: 0;
        overflow-wrap: anywhere;
    }

    .dependency-alternative button {
        flex: 0 0 auto;
        font-size: 11px;
        margin: 0;
        min-width: 5em;
        padding: 0.35em 0.55em;
    }

    .dependency-actions button {
        font-size: 11px;
        margin: 0;
        min-height: 2.15em;
        min-width: 6em;
        padding: 0.35em 0.55em;
    }

    .dependency-actions .dependency-primary-action {
        color: #c7d4e3;
        min-width: 7.2em;
    }

    .dependency-actions .dependency-primary-warn {
        color: #eeb66b;
    }

    .detail-page-menu,
    .deployment-readiness {
        position: relative;
    }

    .detail-panel .panel-title {
        font-size: 21px;
        line-height: 1.35;
    }

    .detail-panel .panel-subtitle {
        margin-top: 5px;
    }

    .detail-panel > .loading-line {
        flex: 0 0 auto;
        margin: 10px 22px;
    }

    .detail-panel .detail-text,
    .detail-panel .changelog-box,
    .detail-panel .changelog-compact-note {
        background: transparent;
        border: 0;
        border-radius: 0;
        padding: 4px 0;
    }

    .detail-panel .detail-facts {
        background: transparent;
        border: 0;
        padding: 0 0 4px;
    }

    .detail-media-nav,
    .thumbnail-nav,
    .thumbnail-count,
    .category-source-badge,
    .file-readiness-chip,
    .dependency-readiness-chip,
    .file-row,
    .author-instruction-row,
    .author-requirement-row,
    .selected-file-notes,
    .detail-conflict-box {
        border-radius: 7px;
    }

    .detail-panel .file-row-selected {
        background: #2c261d;
        border-color: #b88c51;
    }

    .detail-panel .file-row-recommended:not(.file-row-selected) {
        border-color: #668575;
    }

    .detail-panel .file-filter-selected {
        background: #2c261d;
        border-color: #806441;
        color: #eeb66b;
    }

    .detail-panel .detail-media-thumb-active {
        border-color: #eeb66b;
    }

    .detail-panel .detail-actions .track-btn,
    .detail-panel .detail-actions .endorse-btn {
        background: transparent;
        border-color: transparent;
        color: #aeb7c5;
    }

    @media (max-width: 1120px) {
        .catalog-toolbar {
            gap: 8px;
        }
        .catalog-mode-buttons button {
            padding: 5px 9px;
        }
        .nexus-page .view-buttons .cat-btn {
            font-size: 11px;
            padding: 6px;
        }
        .queue-chip small {
            display: none;
        }
        .nexus-page .queue-chip {
            min-height: 34px;
            padding: 6px 8px;
        }
        .vortex-summary {
            grid-template-columns: repeat(3, minmax(0, 1fr));
        }
    }

    @media (max-width: 1080px) {
        .detail-grid {
            display: flex;
            flex-direction: column;
            gap: 18px;
            overflow-y: auto;
            scrollbar-width: thin;
        }

        .detail-main {
            display: contents;
        }

        .detail-side {
            flex: 0 0 auto;
            min-height: auto;
            overflow: visible;
            padding-right: 0;
        }

        .detail-media-frame,
        .detail-media-strip {
            order: 1;
        }
        .detail-text {
            order: 2;
        }
        .detail-side {
            order: 3;
        }
        .changelog-box,
        .changelog-compact-note {
            order: 4;
        }

        .file-picker,
        .selected-file-notes,
        .dependency-box,
        .changelog-box {
            max-height: none;
            min-height: 0;
            overflow-y: visible;
        }

        .detail-text .detail-description-collapsed {
            max-height: 280px;
            overflow: hidden;
        }

        .detail-media-frame {
            min-height: 190px;
        }
        .detail-img {
            height: 220px;
        }
    }

    @media (max-height: 760px) {
        .nexus-page {
            gap: 8px;
        }
        .account-panel {
            padding-bottom: 4px;
        }
        .catalog-panel {
            gap: 8px;
        }
        .queue-chip small {
            display: none;
        }
        .nexus-page .queue-chip {
            min-height: 32px;
            padding: 5px 8px;
        }
        .detail-header {
            padding: 15px 20px 10px;
        }
        .detail-section-nav {
            padding: 0 16px 9px;
        }
        .detail-grid {
            padding: 16px 20px;
        }
        .detail-footer {
            gap: 8px 14px;
            padding: 11px 18px;
        }
        .detail-panel .panel-title {
            font-size: 19px;
        }
        .detail-panel .detail-actions button {
            min-height: 32px;
        }
    }

    @media (max-width: 860px) {
        .account-panel {
            align-items: flex-start;
            flex-wrap: wrap;
        }
        .connect-column {
            align-items: flex-start;
            flex-basis: 100%;
            min-width: 0;
        }
        .connect-row {
            justify-content: flex-start;
        }
        .catalog-toolbar {
            flex-wrap: wrap;
        }
        .view-buttons {
            order: 3;
            flex-basis: 100%;
            justify-content: flex-start;
        }
        .feed-hidden {
            display: none;
        }
        .nexus-card {
            gap: 12px;
            grid-template-columns: 112px minmax(0, 1fr);
            padding: 12px;
        }
        .card-head {
            flex-wrap: wrap;
            gap: 6px;
        }
        .card-pills {
            justify-content: flex-start;
            max-width: 100%;
        }
        .vortex-summary {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }
        .detail-header {
            align-items: flex-start;
        }
        .detail-header-actions {
            flex-wrap: wrap;
            justify-content: flex-end;
        }
        .detail-panel .panel-title {
            font-size: 18px;
        }
        .detail-section-nav span {
            font-size: 10px;
        }
        .detail-section-nav b {
            font-size: 11px;
        }
        .detail-footer {
            grid-template-columns: minmax(0, 1fr) auto;
        }
        .detail-panel .detail-actions button {
            flex: 0 1 auto;
        }
        .file-filter-row {
            grid-template-columns: repeat(2, minmax(0, 1fr));
        }

        .nexus-rich-text :global(.nexus-rich-image-left),
        .nexus-rich-text :global(.nexus-rich-image-right),
        .nexus-rich-text :global(.nexus-rich-float-left),
        .nexus-rich-text :global(.nexus-rich-float-right) {
            float: none;
            margin: 10px 0 0;
            max-width: 100%;
        }
    }
</style>
