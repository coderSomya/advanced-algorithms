/*
numbers = {0,1,....2^w - 1}
*/


pub struct VanEmbdeBoasTree {
    max_value: u32, //max value in the tree
    min_value: u32, //min value in the tree
    cluster_size: u32, //size of the clusters
    clusters: Vec<VanEmbdeBoasTree>, //clusters of the tree
    summary: VanEmbdeBoasTree, //summary of the tree - having one item from each cluster
}

impl VanEmbdeBoasTree {
    pub fn new(cluster_size: u32) -> Self {
        Self { 
            max_value: 0, 
            min_value: 100000, 
            cluster_size, 
            clusters: Vec::new(sqrt(cluster_size), VanEmbdeBoasTree), 
            summary: VanEmbdeBoasTree::new(sqrt(cluster_size)) 
        }
    }

    pub fn insert(self, value: u32){
        let c, i = veb_divide(value, self.cluster_size);

        if self.is_empty(){
            self.min_value = value;
            return;
        }

        if value < self.min_value{
            self.min_value = value;
        }

        if v.clusters[c].is_empty(){
            v.clusters[c].min_value = value;
            v.summary.insert(c);
        }

        v.clusters[c].insert(i);
    }

    pub fn predecessor(self, value: u32) -> u32{
        if self.max_value < value{
            return self.max_value;
        }

        let c, i = veb_divide(value, self.cluster_size);

        if v.clusters[c].min_value < value{
            return v.clusters[c].predecessor(value);
        }

        let summary_predecessor = v.summary.predecessor(c);

        let c_dash, i_dash = veb_divide(summary_predecessor, self.summary.cluster_size);

        return self.clusters[c_dash].max_value;

    }

    fn veb_divide(value: u32, cluster_size: u32) -> (u32, u32){
        /*
        represent a number in binary
        let say 10001001
        then `c` is the first 4 bits, and `i` is the last 4 bits
        so `c` is 1000 and `i` is 1001

        notice if value is at between {0...u} then c and i are between (0, sqrt(u)-1)
        */
        let mask = (1 << sqrt(cluster_size)) - 1;
        let c = value >> sqrt(cluster_size);
        let i = value & mask;
        return (c, i);
    }

    fn is_empty(self) -> bool{
        // if all clusters are empty
        if v.cluster_size == 0 {
            return true;
        }
        if self.clusters.iter().all(|cluster| cluster.is_empty()){
            return true;
        }
        return false;
    }
}



