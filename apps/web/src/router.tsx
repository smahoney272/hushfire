import {
  createRootRoute,
  createRoute,
  createRouter,
  type RouterHistory,
} from "@tanstack/react-router";
import { AccountScreen } from "./account/AccountScreen";
import { DiscordReturnScreen, EmailLinkScreen, SignInScreen } from "./account/SignInScreen";
import { ConsoleSafetyScreen } from "./console/ConsoleSafetyScreen";
import { CountriesScreen } from "./console/CountriesScreen";
import { CountsScreen } from "./console/CountsScreen";
import { DashboardScreen } from "./console/DashboardScreen";
import { GamesScreen } from "./console/GamesScreen";
import { LogScreen } from "./console/LogScreen";
import { NoticesScreen } from "./console/NoticesScreen";
import { SafeguardingScreen } from "./console/SafeguardingScreen";
import { TeamScreen } from "./console/TeamScreen";
import { WordsScreen } from "./console/WordsScreen";
import { DirectoryRoute, layoutInSearch } from "./directory/DirectoryScreen";
import { SetupsScreen } from "./directory/SetupsScreen";
import { ChangeListingRoute, ListingRoute } from "./directory/ListingScreen";
import { InvitedRoute } from "./directory/InvitedScreen";
import { HostRoute } from "./directory/HostScreen";
import { HostWordsRoute } from "./directory/HostWordsScreen";
import { MakeListingRoute } from "./directory/MakeListingScreen";
import { PlayNowRoute } from "./directory/PlayNowScreen";
import { RecordRoute } from "./directory/RecordScreen";
import { HomeScreen } from "./home/HomeScreen";
import { InPersonScreen } from "./in-person/InPersonScreen";
import { CaseRoute } from "./moderation/CaseScreen";
import { DecisionRoute } from "./moderation/DecisionScreen";
import { DeskScreen } from "./moderation/DeskScreen";
import { GroupReportsRoute, SpaceReportsRoute } from "./moderation/PlaceDeskScreen";
import { GamesThereRoute } from "./history/GamesThereScreen";
import { HistoryScreen } from "./history/HistoryScreen";
import { OwnRecapRoute, RecapThereRoute, SharedRecapRoute } from "./history/RecapScreen";
import { RanScreen } from "./history/RanScreen";
import { SpaceStatsRoute } from "./history/SpaceStatsScreen";
import { OthersSeeScreen } from "./person/OthersSeeScreen";
import { FriendRoute, MateRoute, MemberRoute } from "./person/PersonScreen";
import { FriendsScreen } from "./friends/FriendsScreen";
import { ReachScreen } from "./friends/ReachScreen";
import { ConversationRoute } from "./messages/ConversationScreen";
import { MessagesScreen } from "./messages/MessagesScreen";
import { TeamThreadRoute } from "./messages/TeamThreadScreen";
import { TeamThreadsRoute } from "./messages/TeamThreadsScreen";
import { NewsEmailScreen } from "./news/EmailScreen";
import { FollowsRoute } from "./news/FollowsScreen";
import { NewsScreen } from "./news/NewsScreen";
import { PacksScreen } from "./packs/PacksScreen";
import { ReportProgressRoute } from "./report/ReportProgressScreen";
import { ProfileScreen } from "./profile/ProfileScreen";
import { packInSearch, ReportScreen } from "./report/ReportScreen";
import { RoleSheetRoute } from "./role-sheet/RoleSheetScreen";
import { leftOutInSearch } from "./role-sheet/links";
import { OverlayRoute } from "./room/overlay/Overlay";
import { overlayInSearch } from "./room/overlay/parts";
import { OnlineRoute, placeInSearch, RoomRoute, WatchRoute } from "./room/RoomRoute";
import { SafetyScreen } from "./safety/SafetyScreen";
import { SetupScreen } from "./setup/SetupScreen";
import { SettingsScreen } from "./settings/SettingsScreen";
import { GroupRoute } from "./spaces/GroupScreen";
import { JoinRoute } from "./spaces/JoinScreen";
import { OwnerlessScreen } from "./spaces/OwnerlessScreen";
import { LeaguesRoute } from "./spaces/LeaguesScreen";
import { GroupLogRoute, SpaceLogRoute } from "./spaces/PlaceLogScreen";
import { PackMakerRoute } from "./spaces/PackMakerScreen";
import { SpacePacksRoute } from "./spaces/SpacePacksScreen";
import { SpaceRoute } from "./spaces/SpaceScreen";
import { SpacesScreen } from "./spaces/SpacesScreen";
import { TableDisplay } from "./in-person/display/TableDisplay";
import { AppShell } from "./shell/AppShell";
import { TableScreen } from "./table/TableScreen";

const rootRoute = createRootRoute({ component: AppShell });

const routeTree = rootRoute.addChildren([
  createRoute({ getParentRoute: () => rootRoute, path: "/", component: HomeScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/in-person",
    component: () => <InPersonScreen />,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/in-person/table",
    component: TableDisplay,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/online",
    component: OnlineRoute,
    validateSearch: placeInSearch,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/online/$room", component: RoomRoute }),
  createRoute({ getParentRoute: () => rootRoute, path: "/watch/$link", component: WatchRoute }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/watch/$link/overlay",
    component: OverlayRoute,
    validateSearch: overlayInSearch,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/table/sample",
    component: () => <TableScreen />,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/settings", component: SettingsScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/roles/$game",
    component: RoleSheetRoute,
    validateSearch: leftOutInSearch,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/sign-in", component: SignInScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/sign-in/email",
    component: EmailLinkScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/sign-in/discord",
    component: DiscordReturnScreen,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/account", component: AccountScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/account/profile",
    component: ProfileScreen,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/spaces", component: SpacesScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/spaces/$space", component: SpaceRoute }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/packs",
    component: SpacePacksRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/packs/make",
    component: PackMakerRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/groups/$group", component: GroupRoute }),
  createRoute({ getParentRoute: () => rootRoute, path: "/setups", component: SetupsScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/you/games", component: HistoryScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/you/games/ran",
    component: RanScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/you/games/$game",
    component: OwnRecapRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/recaps/$link",
    component: SharedRecapRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/games",
    component: GamesThereRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/stats",
    component: SpaceStatsRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/games/$game",
    component: RecapThereRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/friends", component: FriendsScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/friends/reach", component: ReachScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/friends/$friend",
    component: FriendRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/friends/played/$mate",
    component: MateRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/members/$member",
    component: MemberRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/profile/others",
    component: OthersSeeScreen,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/messages", component: MessagesScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/messages/$conversation",
    component: ConversationRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/team-messages/$thread",
    component: TeamThreadRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/messages",
    component: TeamThreadsRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/news", component: NewsScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/news/email", component: NewsEmailScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/news/follows", component: FollowsRoute }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games",
    component: DirectoryRoute,
    validateSearch: layoutInSearch,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/now",
    component: PlayNowRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/record",
    component: RecordRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/$listing",
    component: ListingRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/$listing/change",
    component: ChangeListingRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/$listing/invited/$invite",
    component: InvitedRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/games/$listing/host",
    component: HostRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/host",
    component: HostWordsRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/list-game",
    component: MakeListingRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/groups/$group/list-game",
    component: MakeListingRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/join/$invite", component: JoinRoute }),
  createRoute({ getParentRoute: () => rootRoute, path: "/setup", component: SetupScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console", component: DashboardScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console/team", component: TeamScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/safeguarding",
    component: SafeguardingScreen,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console/log", component: LogScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console/games", component: GamesScreen }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console/packs", component: PacksScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/notices",
    component: NoticesScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/safety",
    component: ConsoleSafetyScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/countries",
    component: CountriesScreen,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/console/words", component: WordsScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/transparency",
    component: CountsScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/console/spaces",
    component: OwnerlessScreen,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/log",
    component: SpaceLogRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/leagues",
    component: LeaguesRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/groups/$group/log",
    component: GroupLogRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/safety", component: SafetyScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/report",
    component: ReportScreen,
    validateSearch: packInSearch,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/report/$report",
    component: ReportProgressRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/decision/$action",
    component: DecisionRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/moderation", component: DeskScreen }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/spaces/$space/reports",
    component: SpaceReportsRoute,
  }),
  createRoute({
    getParentRoute: () => rootRoute,
    path: "/groups/$group/reports",
    component: GroupReportsRoute,
  }),
  createRoute({ getParentRoute: () => rootRoute, path: "/moderation/$case", component: CaseRoute }),
]);

/** Creates the app's router, with an optional history for tests. */
export function createAppRouter(history?: RouterHistory) {
  return createRouter({ routeTree, ...(history ? { history } : {}) });
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
