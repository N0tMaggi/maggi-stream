/** The parts of Jellyfin's DTOs that this client reads. Everything may be missing. */

export interface QueryResultDto<T> {
  Items?: T[] | null;
  TotalRecordCount?: number;
}

export interface UserDataDto {
  PlaybackPositionTicks?: number;
  PlayedPercentage?: number | null;
  UnplayedItemCount?: number | null;
  IsFavorite?: boolean;
  Played?: boolean;
}

export interface PersonDto {
  Id?: string;
  Name?: string | null;
  Role?: string | null;
  PrimaryImageTag?: string | null;
}

export interface ItemDto {
  Id: string;
  Name?: string | null;
  Type?: string;
  CollectionType?: string | null;
  Overview?: string | null;
  Taglines?: string[] | null;
  Genres?: string[] | null;
  Studios?: { Name?: string | null }[] | null;
  People?: PersonDto[] | null;
  ProductionYear?: number | null;
  RunTimeTicks?: number | null;
  CommunityRating?: number | null;
  OfficialRating?: string | null;
  SeriesId?: string | null;
  SeriesName?: string | null;
  SeriesPrimaryImageTag?: string | null;
  SeasonId?: string | null;
  IndexNumber?: number | null;
  ParentIndexNumber?: number | null;
  ImageTags?: Partial<Record<string, string>> | null;
  BackdropImageTags?: string[] | null;
  ParentBackdropItemId?: string | null;
  ParentBackdropImageTags?: string[] | null;
  ParentThumbItemId?: string | null;
  ParentThumbImageTag?: string | null;
  ParentLogoItemId?: string | null;
  ParentLogoImageTag?: string | null;
  UserData?: UserDataDto | null;
  MediaSources?: MediaSourceDto[] | null;
}

export interface MediaStreamDto {
  Index: number;
  Type?: string;
  Codec?: string | null;
  Language?: string | null;
  DisplayTitle?: string | null;
  Title?: string | null;
  Width?: number | null;
  Height?: number | null;
  BitRate?: number | null;
  Channels?: number | null;
  AverageFrameRate?: number | null;
  RealFrameRate?: number | null;
  VideoRange?: string | null;
  IsDefault?: boolean;
  IsForced?: boolean;
  IsTextSubtitleStream?: boolean;
  IsExternal?: boolean;
  DeliveryMethod?: string | null;
  DeliveryUrl?: string | null;
  IsExternalUrl?: boolean | null;
}

export interface MediaSourceDto {
  Id?: string | null;
  Name?: string | null;
  Container?: string | null;
  Size?: number | null;
  Bitrate?: number | null;
  ETag?: string | null;
  RunTimeTicks?: number | null;
  MediaStreams?: MediaStreamDto[] | null;
  DefaultAudioStreamIndex?: number | null;
  DefaultSubtitleStreamIndex?: number | null;
  SupportsDirectPlay?: boolean;
  TranscodingUrl?: string | null;
}

export interface RemoteSubtitleDto {
  Id?: string | null;
  Name?: string | null;
  ProviderName?: string | null;
  Format?: string | null;
  CommunityRating?: number | null;
  DownloadCount?: number | null;
  IsHashMatch?: boolean | null;
  AiTranslated?: boolean | null;
  MachineTranslated?: boolean | null;
  Forced?: boolean | null;
  HearingImpaired?: boolean | null;
}

export interface PlaybackInfoDto {
  MediaSources?: MediaSourceDto[] | null;
  PlaySessionId?: string | null;
  ErrorCode?: string | null;
}
