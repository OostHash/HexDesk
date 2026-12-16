import { useQuery } from "@tanstack/react-query";
import { invoke } from "./invoke";

/** The stores hold ownership, so they are under ["items"], which catalogue and inventory events refresh. */
export const catalogKeys = {
  syndicates: ["items", "syndicates"] as const,
  /** Also refreshed with the worldstate, which brings the rotating traders' offers. */
  vendors: ["items", "vendors"] as const,
};

/** Syndicate stores and dojo research labs in one list (backend order, labs last). */
export function useSyndicateStores() {
  return useQuery({
    queryKey: catalogKeys.syndicates,
    queryFn: async () => {
      const [syndicates, labs] = await Promise.all([invoke("get_syndicate_stores"), invoke("get_research_lab_stores")]);
      return [...syndicates, ...labs];
    },
    staleTime: Infinity,
  });
}

/** Vendors and rotating traders (backend order: catalogue vendors, then the traders). */
export function useVendorStores() {
  return useQuery({
    queryKey: catalogKeys.vendors,
    queryFn: () => invoke("get_vendor_stores"),
    staleTime: Infinity,
  });
}

export const imageKeys = { baseUrl: ["image-base-url"] as const };

/** Base URL of the local image server; until it is known, items show their fallback. */
export function useImageBaseUrl(): string | undefined {
  return useQuery({
    queryKey: imageKeys.baseUrl,
    queryFn: () => invoke("get_img_cache_dir"),
    staleTime: Infinity,
  }).data;
}

/**
 * Where to load an item's icon from: the local image server, which finds it
 * by the item's unique name (src/backend/crates/image/src/schema.rs). Empty
 * shows the fallback.
 */
export function imageSources(uniqueName: string | null | undefined, baseUrl: string | undefined): string[] {
  return uniqueName && baseUrl ? [`${baseUrl}/icon${uniqueName}`] : [];
}

/** Removes every stored item image; `images-cleared` then has each window load them again. */
export const clearImages = () => invoke("clear_images");
