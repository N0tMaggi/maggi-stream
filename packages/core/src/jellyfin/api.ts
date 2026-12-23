import type {
  ImageKind, ItemQuery, Library, MediaApi, MediaItem, MediaItemDetails, Page, Person, PlaybackProgress,
  PlaybackRequest, PlaybackSource, RemoteSubtitle, User,
} from "../media.ts";
import type { Query, SessionUser, Transport } from "../transport.ts";
import type { DeviceProfile } from "./device-profile.ts";
import type { ItemDto, PlaybackInfoDto, QueryResultDto, RemoteSubtitleDto } from "./dto.ts";
import { toItemType, toLibrary, toMediaItem, toMediaItemDetails } from "./map.ts";
import { playbackInfoBody, progressBody, stoppedBody, toPlaybackSource } from "./playback.ts";
import { toRemoteSubtitles } from "./remote-subtitles.ts";

const LIST_FIELDS = "Overview,Genres";
const IMAGE_TYPE: Readonly<Record<ImageKind, string>> = {
  poster: "Primary", backdrop: "Backdrop", thumb: "Thumb", logo: "Logo",
};
const SORT_BY: Readonly<Record<NonNullable<ItemQuery["sort"]>, string>> = {
  name: "SortName",
  added: "DateCreated,SortName",
  released: "PremiereDate,ProductionYear,SortName",
  rating: "CommunityRating,SortName",
  random: "Random",
};

const toUser = ({ id, name, avatarTag, canManageSubtitles }: SessionUser): User => ({
  id, name, hasAvatar: avatarTag !== null, canManageSubtitles,
});

const segment = encodeURIComponent;

export class JellyfinApi implements MediaApi {
  readonly #transport: Transport;
  readonly #profile: DeviceProfile;

  constructor(transport: Transport, profile: DeviceProfile) {
    this.#transport = transport;
    this.#profile = profile;
  }

  async session(): Promise<User | null> {
    const user = await this.#transport.session();
    return user && toUser(user);
  }

  async login(username: string, password: string): Promise<User> {
    return toUser(await this.#transport.login(username, password));
  }

  logout(): Promise<void> {
    return this.#transport.logout();
  }

  async libraries(): Promise<Library[]> {
    const { Items } = await this.#get<QueryResultDto<ItemDto>>("/UserViews");
    return (Items ?? []).flatMap((dto) => toLibrary(dto) ?? []);
  }

  resume(limit = 12): Promise<MediaItem[]> {
    return this.#list("/UserItems/Resume", { Limit: limit, MediaTypes: "Video" });
  }

  nextUp(limit = 12): Promise<MediaItem[]> {
    // Started episodes are already part of `resume`.
    return this.#list("/Shows/NextUp", { Limit: limit, EnableResumable: false });
  }

  async latest(libraryId: string, limit = 16): Promise<MediaItem[]> {
    const items = await this.#get<ItemDto[]>("/Items/Latest", { ParentId: libraryId, Limit: limit, Fields: LIST_FIELDS });
    return items.map(toMediaItem);
  }

  async items(query: ItemQuery): Promise<Page<MediaItem>> {
    const kinds = query.kinds ?? ["movie", "series", "collection"];
    const result = await this.#get<QueryResultDto<ItemDto>>("/Items", {
      Recursive: true,
      CollapseBoxSetItems: false,
      Fields: LIST_FIELDS,
      ParentId: query.libraryId,
      IncludeItemTypes: kinds.map(toItemType).join(","),
      SearchTerm: query.search,
      Genres: query.genre,
      IsFavorite: query.favorite,
      IsPlayed: query.unplayed === undefined ? undefined : !query.unplayed,
      SortBy: query.sort && SORT_BY[query.sort],
      SortOrder: query.sort && (query.descending ? "Descending" : "Ascending"),
      StartIndex: query.offset,
      Limit: query.limit,
    });
    const items = (result.Items ?? []).map(toMediaItem);
    return { items, total: result.TotalRecordCount ?? items.length };
  }

  async genres(libraryId: string): Promise<string[]> {
    const { Items } = await this.#get<QueryResultDto<ItemDto>>("/Genres", {
      ParentId: libraryId, SortBy: "SortName", IncludeItemTypes: "Movie,Series",
    });
    return (Items ?? []).flatMap((genre) => genre.Name || []);
  }

  async item(id: string): Promise<MediaItemDetails> {
    return toMediaItemDetails(await this.#get<ItemDto>(`/Items/${segment(id)}`));
  }

  seasons(seriesId: string): Promise<MediaItem[]> {
    return this.#list(`/Shows/${segment(seriesId)}/Seasons`);
  }

  episodes(seriesId: string, seasonId: string): Promise<MediaItem[]> {
    return this.#list(`/Shows/${segment(seriesId)}/Episodes`, { SeasonId: seasonId });
  }

  similar(id: string, limit = 12): Promise<MediaItem[]> {
    return this.#list(`/Items/${segment(id)}/Similar`, { Limit: limit });
  }

  setFavorite(id: string, favorite: boolean): Promise<void> {
    return this.#transport.request(favorite ? "POST" : "DELETE", `/UserFavoriteItems/${segment(id)}`);
  }

  setPlayed(id: string, played: boolean): Promise<void> {
    return this.#transport.request(played ? "POST" : "DELETE", `/UserPlayedItems/${segment(id)}`);
  }

  async searchSubtitles(itemId: string, language: string): Promise<RemoteSubtitle[]> {
    const path = `/Items/${segment(itemId)}/RemoteSearch/Subtitles/${segment(language)}`;
    return toRemoteSubtitles(await this.#get<RemoteSubtitleDto[]>(path));
  }

  downloadSubtitle(itemId: string, subtitleId: string): Promise<void> {
    return this.#transport.request("POST", `/Items/${segment(itemId)}/RemoteSearch/Subtitles/${segment(subtitleId)}`);
  }

  async playback(request: PlaybackRequest): Promise<PlaybackSource> {
    const info = await this.#transport.request<PlaybackInfoDto>("POST", `/Items/${segment(request.itemId)}/PlaybackInfo`, {
      body: playbackInfoBody(request, this.#profile),
    });
    return toPlaybackSource(this.#transport, request, info);
  }

  reportStart(progress: PlaybackProgress): Promise<void> {
    return this.#transport.request("POST", "/Sessions/Playing", { body: progressBody(progress) });
  }

  reportProgress(progress: PlaybackProgress): Promise<void> {
    return this.#transport.request("POST", "/Sessions/Playing/Progress", { body: progressBody(progress) });
  }

  reportStopped(progress: PlaybackProgress): Promise<void> {
    return this.#transport.request("POST", "/Sessions/Playing/Stopped", {
      body: stoppedBody(progress), keepalive: true,
    });
  }

  imageUrl(item: MediaItem, kind: ImageKind, width: number): string | null {
    const image = item.images[kind];
    if (!image) return null;
    const isEpisodeStill = kind === "thumb" && item.kind === "episode" && image.itemId === item.id;
    return this.#image(image.itemId, isEpisodeStill ? "Primary" : IMAGE_TYPE[kind], image.tag, width);
  }

  personImageUrl(person: Person, width: number): string | null {
    return person.imageTag && this.#image(person.id, "Primary", person.imageTag, width);
  }

  avatarUrl(user: User): string | null {
    return user.hasAvatar ? this.#transport.url("/UserImage", { UserId: user.id }) : null;
  }

  #image(itemId: string, type: string, tag: string, width: number): string {
    return this.#transport.url(`/Items/${segment(itemId)}/Images/${type}`, {
      Tag: tag, MaxWidth: Math.round(width), Quality: 90,
    });
  }

  #get<T>(path: string, query?: Query): Promise<T> {
    return this.#transport.request<T>("GET", path, query && { query });
  }

  async #list(path: string, query?: Query): Promise<MediaItem[]> {
    const { Items } = await this.#get<QueryResultDto<ItemDto>>(path, { Fields: LIST_FIELDS, ...query });
    return (Items ?? []).map(toMediaItem);
  }
}
