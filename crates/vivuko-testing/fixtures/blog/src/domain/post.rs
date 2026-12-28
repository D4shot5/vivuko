use vivuko::types::{Id, Permission, Uuid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Id)]
pub struct PostId(Uuid);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub id: PostId,
    pub title: String,
    pub summary: String,
    pub likes: i32,
}

#[derive(Permission)]
#[permission(name = "posts:like", on = PostId)]
pub struct LikePost;

#[derive(Permission)]
#[permission(name = "posts:delete", on = Post)]
pub struct DeletePost;
